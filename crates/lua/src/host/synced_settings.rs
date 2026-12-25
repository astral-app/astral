use serde_json::{Value, json};

use crate::discord::synced_settings::{Group, changes, data_version, read};
use crate::handle::Lua;

use super::api::Outcome;
use super::install::{decode_base64, encode_base64};

fn group(lua: &mut Lua) -> Result<Group, String> {
    lua.check_text(1)
        .ok()
        .and_then(|name| Group::named(&name))
        .ok_or_else(|| "synced settings are \"preferences\" or \"frecency\"".to_owned())
}

fn packed(lua: &mut Lua) -> Result<Vec<u8>, String> {
    core::str::from_utf8(lua.check_bytes(2)?)
        .ok()
        .and_then(decode_base64)
        .ok_or_else(|| "the settings aren't valid base64".to_owned())
}

pub fn read_synced_settings(lua: &mut Lua) -> Outcome {
    let group = group(lua)?;
    let settings = packed(lua)?;

    match read(group, &settings) {
        Some(settings) => lua.push_json(&Value::Object(settings), 0),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn change_synced_settings(lua: &mut Lua) -> Outcome {
    let group = group(lua)?;
    let settings = packed(lua)?;
    let before = read(group, &settings).ok_or("the settings can't be read")?;
    let mut after = lua
        .to_json(3, 0)
        .ok_or("settings hold only text, numbers, true or false, and tables of those")?;
    crate::json::restore_shape(&Value::Object(before), &mut after);

    let changed = changes(group, &settings, &after)?;

    if changed.is_empty() {
        lua.push_nil();
        return Ok(1);
    }

    let mut body = json!({ "settings": encode_base64(&changed) });

    if let Some(version) = data_version(&settings) {
        body["required_data_version"] = Value::from(version);
    }

    lua.push_json(&body, 0);

    Ok(1)
}
