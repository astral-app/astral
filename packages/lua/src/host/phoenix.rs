use crate::handle::Lua;
use serde_json::{Map, Value, json};

use super::api::{Outcome, check_text, opt_text, push_flag};
use crate::api::{self as lua, LuaState};
use crate::host::{self as host, Plugin};
use crate::json::{push_json, to_json};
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
    permission
        .strip_prefix(PERMISSION_PREFIX)
        .filter(|module| !module.is_empty() && module.bytes().all(|byte| byte.is_ascii_alphanumeric()))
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

fn caller(state: *mut LuaState) -> Result<&'static mut Plugin, String> {
    let plugin = host::plugin_of(state);
    if plugin.is_null() {
        return Err("astral.phoenix is only available to plugins".into());
    }
    Ok(unsafe { &mut *plugin })
}

unsafe fn arguments_at(state: *mut LuaState) -> Result<Value, String> {
    if unsafe { lua::lua_type(state, 3) } <= lua::TNIL {
        return Ok(Value::Null);
    }
    unsafe { to_json(state, 3, 0) }.ok_or_else(|| "astral.phoenix.call: arguments must be JSON-like".to_owned())
}

unsafe fn callback_index(state: *mut LuaState) -> Option<core::ffi::c_int> {
    [4, 5]
        .into_iter()
        .find(|index| unsafe { lua::lua_type(state, *index) } == lua::TFUNCTION)
}

unsafe fn body_at(state: *mut LuaState) -> Result<String, String> {
    if unsafe { lua::lua_type(state, 4) } == lua::TFUNCTION {
        return Ok(String::new());
    }
    unsafe { opt_text(state, 4, "") }
}

pub fn call(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let plugin = caller(state)?;
    let module = unsafe { check_text(state, 1) }?;
    let method = unsafe { check_text(state, 2) }?;
    if !may_call(plugin, &module) {
        return Err(format!(
            "astral.phoenix.call: calling {module} needs '{PERMISSION_PREFIX}{module}' in manifest.toml's permissions"
        ));
    }
    let arguments = unsafe { arguments_at(state) }?;
    let body = unsafe { body_at(state) }?;
    let name = format!("{module}.{method}");
    match unsafe { callback_index(state) } {
        Some(index) => unsafe { call_answered(state, plugin, &name, &arguments, &body, index) },
        None => match host_send::call_json(&name, &arguments, body.as_bytes()) {
            Ok(()) => unsafe { push_flag(state, true) },
            Err(error) => unsafe { push_failure(state, &error) },
        },
    }
}

unsafe fn push_failure(state: *mut LuaState, error: &str) -> Outcome {
    unsafe { lua::lua_pushboolean(state, 0) };
    unsafe { lua::push_str(state, error) };
    Ok(2)
}

unsafe fn call_answered(
    state: *mut LuaState,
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
    let reference = unsafe {
        lua::lua_pushvalue(state, index);
        lua::reference(state)
    };
    plugin.phoenix_calls.insert(request, reference);
    let answered = Box::new(move |answer: Value| host::complete_phoenix_call(request, Ok(answer)));
    if let Err(error) = host_send::call_json_answered(name, arguments, body.as_bytes(), answered) {
        if let Some(reference) = plugin.phoenix_calls.remove(&request) {
            unsafe { lua::release(state, reference) };
        }
        return unsafe { push_failure(state, &error) };
    }
    unsafe { push_flag(state, true) }
}

pub fn methods(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let plugin = caller(state)?;
    let filter = unsafe { opt_text(state, 1, "") }?;
    let names: Map<String, Value> = host_names::matching(&filter)
        .into_iter()
        .filter(|(name, _)| may_call(plugin, name.split('.').next().unwrap_or_default()))
        .map(|(name, number)| (name, json!(number)))
        .collect();
    unsafe { push_json(state, &Value::Object(names), 0) };
    Ok(1)
}
