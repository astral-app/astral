use crate::handle::Lua;
use serde_json::{Map, Value, json};

use super::api::Outcome;
use super::platform_call::Call;
use super::{Platform, inspector, platform, platform_flag};
use crate::diagnostics::disk_full;
use crate::support::image_cache;

fn snake_case(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);

    for character in key.chars() {
        if character.is_ascii_uppercase() {
            out.push('_');
            out.push(character.to_ascii_lowercase());
        } else {
            out.push(character);
        }
    }

    out
}

pub fn snake_keys(entry: &Value) -> Value {
    match entry {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (snake_case(key), value.clone()))
                .collect::<Map<String, Value>>(),
        ),
        other => other.clone(),
    }
}

fn app_icon_state() -> Value {
    match platform(Call::AppIcons) {
        Platform::Value(state) => state,
        _ => Value::Null,
    }
}

pub fn app_icons(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.app_icons")?;
    let current = app_icon_state();
    let icons = json!({
        "supported": current["supported"].as_bool().unwrap_or(false),
        "current": current["current"].as_str().unwrap_or_default(),
        "icons": current["icons"].as_array().cloned().unwrap_or_default(),
    });
    lua.push_json(&icons, 0);

    Ok(1)
}

pub fn set_app_icon(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.set_app_icon")?;
    let name = lua.opt_text(1, "")?;

    lua.push_bool(platform_flag(Call::SetAppIcon { name: &name }));

    Ok(1)
}

pub fn local_addons(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.local_addons")?;
    let addons = crate::runtime::runtime().map_or_else(|| json!([]), |app| app.local_addons());
    lua.push_json(&addons, 0);

    Ok(1)
}

pub fn channel_name(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.channel_name")?;
    let channel = lua.check_text(1)?;

    match astral_discord::cache::channel_name(&channel) {
        Some(name) => lua.push_str(&name),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn add_home_icon(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.add_home_icon")?;
    lua.push_bool(platform_flag(Call::AddHomeIcon));

    Ok(1)
}

pub fn add_theme_picture(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.add_theme_picture")?;
    let url = lua.check_text(1)?;
    lua.push_bool(platform_flag(Call::AddThemePicture { url: &url }));

    Ok(1)
}

pub fn set_cutout(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.set_cutout")?;
    let visible = lua.to_bool(1);
    lua.push_bool(platform_flag(Call::SetCutout { visible }));

    Ok(1)
}

pub fn network_recording(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.network_recording")?;
    lua.push_bool(inspector::recording());

    Ok(1)
}

pub fn set_network_recording(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.set_network_recording")?;
    inspector::set_recording(lua.to_bool(1));

    Ok(0)
}

pub fn network_requests(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.network_requests")?;
    let entries: Vec<Value> = inspector::list(0)
        .as_array()
        .map(|entries| entries.iter().map(snake_keys).collect())
        .unwrap_or_default();
    lua.push_json(&Value::Array(entries), 0);

    Ok(1)
}

pub fn clear_network(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.clear_network")?;
    inspector::clear();

    Ok(0)
}

pub fn storage_state() -> Value {
    let free = image_cache::directory().and_then(|directory| disk_full::free_bytes(directory));
    let failure = disk_full::latest_failure();

    json!({
        "free": free,
        "low": disk_full::is_low(free),
        "threshold": disk_full::LOW_STORAGE_BYTES,
        "failed_at": failure.as_ref().map(|(at, _)| *at),
        "failed_file": failure.map(|(_, file)| file),
    })
}

pub fn storage(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.client.storage")?;
    lua.push_json(&storage_state(), 0);

    Ok(1)
}
