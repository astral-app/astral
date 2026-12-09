use crate::handle::Lua;
use serde_json::{Map, Value, json};

use super::api::{Outcome, push_flag, require_internal};
use super::inspector;
use crate::api as lua;
use crate::bridge::{self as host, Reply, Request};
use crate::diagnostics::disk_full;
use crate::json::push_json;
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
    match host::request(Request::AppIcons) {
        Reply::Text(Some(text)) => serde_json::from_str(&text).unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

pub fn app_icons(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.app_icons") }?;
    let current = app_icon_state();
    let icons = json!({
        "supported": current["supported"].as_bool().unwrap_or(false),
        "current": current["current"].as_str().unwrap_or_default(),
        "icons": current["icons"].as_array().cloned().unwrap_or_default(),
    });
    unsafe { push_json(state, &icons, 0) };

    Ok(1)
}

pub fn set_app_icon(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.set_app_icon") }?;
    let name = unsafe { super::api::opt_text(state, 1, "") }?;

    unsafe {
        push_flag(
            state,
            host::request(Request::SetAppIcon { name: &name }).flag(),
        )
    }
}

pub fn set_cutout(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.set_cutout") }?;
    let visible = unsafe { lua::lua_toboolean(state, 1) } != 0;

    unsafe { push_flag(state, host::request(Request::SetCutout { visible }).flag()) }
}

pub fn network_recording(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.network_recording") }?;

    unsafe { push_flag(state, inspector::recording()) }
}

pub fn set_network_recording(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.set_network_recording") }?;
    inspector::set_recording(unsafe { lua::lua_toboolean(state, 1) } != 0);

    Ok(0)
}

pub fn network_requests(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.network_requests") }?;
    let entries: Vec<Value> = inspector::list(0)
        .as_array()
        .map(|entries| entries.iter().map(snake_keys).collect())
        .unwrap_or_default();
    unsafe { push_json(state, &Value::Array(entries), 0) };

    Ok(1)
}

pub fn clear_network(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.clear_network") }?;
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
    let state = lua.as_ptr();
    unsafe { require_internal(state, "astral.client.storage") }?;
    unsafe { push_json(state, &storage_state(), 0) };

    Ok(1)
}
