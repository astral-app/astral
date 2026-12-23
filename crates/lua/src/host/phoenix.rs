use crate::handle::Lua;
use serde_json::{Map, Value, json};

use super::api::Outcome;
use crate::host::{self as host, Plugin};
use crate::wire::{host_names, host_send};

pub const PERMISSION_PREFIX: &str = "phoenix.";
const MAX_PENDING_CALLS: usize = 64;

const WITHHELD_MODULES: &[&str] = &[
    "AppAttest",
    "Crypto",
    "GooglePlayBilling",
    "PlayIntegrity",
    "ProductionWrite",
    "StoreKit",
];

pub fn module_of_permission(permission: &str) -> Option<&str> {
    permission.strip_prefix(PERMISSION_PREFIX).filter(|module| {
        !module.is_empty() && module.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

pub fn withheld(module: &str) -> bool {
    WITHHELD_MODULES.contains(&module)
}

fn may_call(plugin: &Plugin, module: &str) -> bool {
    if plugin.internal {
        return true;
    }

    !withheld(module)
        && plugin
            .package
            .permissions
            .iter()
            .any(|permission| module_of_permission(permission) == Some(module))
}

fn caller(lua: &Lua) -> Result<&'static mut Plugin, String> {
    let plugin = host::plugin_of(lua.as_ptr());

    if plugin.is_null() {
        return Err("astral.phoenix is only available to plugins".into());
    }

    Ok(unsafe { &mut *plugin })
}

fn arguments_at(lua: &mut Lua) -> Result<Value, String> {
    if lua.is_none_or_nil(3) {
        return Ok(Value::Null);
    }

    lua.to_json(3, 0)
        .ok_or_else(|| "astral.phoenix.call: arguments must be JSON-like".to_owned())
}

fn callback_index(lua: &Lua) -> Option<core::ffi::c_int> {
    [4, 5].into_iter().find(|index| lua.is_function(*index))
}

fn body_at(lua: &Lua) -> Result<String, String> {
    if lua.is_function(4) {
        return Ok(String::new());
    }

    lua.opt_text(4, "")
}

pub fn call(lua: &mut Lua) -> Outcome {
    let plugin = caller(lua)?;
    let module = lua.check_text(1)?;
    let method = lua.check_text(2)?;

    if !may_call(plugin, &module) {
        return Err(format!(
            "astral.phoenix.call: calling {module} needs '{PERMISSION_PREFIX}{module}' in manifest.toml's permissions"
        ));
    }

    let arguments = arguments_at(lua)?;
    let body = body_at(lua)?;
    let name = format!("{module}.{method}");

    match callback_index(lua) {
        Some(index) => call_answered(lua, plugin, &name, &arguments, &body, index),
        None => match host_send::call_json(&name, &arguments, body.as_bytes()) {
            Ok(()) => {
                lua.push_bool(true);
                Ok(1)
            }
            Err(error) => push_failure(lua, &error),
        },
    }
}

fn push_failure(lua: &mut Lua, error: &str) -> Outcome {
    lua.push_bool(false);
    lua.push_str(error);

    Ok(2)
}

fn call_answered(
    lua: &mut Lua,
    plugin: &mut Plugin,
    name: &str,
    arguments: &Value,
    body: &str,
    index: core::ffi::c_int,
) -> Outcome {
    if plugin.phoenix_calls.len() >= MAX_PENDING_CALLS {
        return Err("astral.phoenix.call: too many calls are waiting for answers".into());
    }

    let request = host::next_request();
    let callback = host::Callback::at(lua, plugin, index);
    plugin.phoenix_calls.insert(request, callback);
    let answered = Box::new(move |answer: Value| host::complete_phoenix_call(request, Ok(answer)));

    if let Err(error) = host_send::call_json_answered(name, arguments, body.as_bytes(), answered) {
        if let Some(callback) = plugin.phoenix_calls.remove(&request) {
            lua.release(callback.reference);
        }

        return push_failure(lua, &error);
    }

    lua.push_bool(true);

    Ok(1)
}

pub fn methods(lua: &mut Lua) -> Outcome {
    let plugin = caller(lua)?;
    let filter = lua.opt_text(1, "")?;
    let names: Map<String, Value> = host_names::matching(&filter)
        .into_iter()
        .filter(|(name, _)| may_call(plugin, name.split('.').next().unwrap_or_default()))
        .map(|(name, number)| (name, json!(number)))
        .collect();
    lua.push_json(&Value::Object(names), 0);

    Ok(1)
}
