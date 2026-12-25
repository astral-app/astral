use crate::handle::Lua;
use serde_json::{Map, Value, json};

use super::api::Outcome;
use super::native_rules::{self, Rule};
use super::permission_prompt::{self, Decision};
use crate::host::{self as host, Plugin};
use crate::wire::{host_names, host_send};

pub const PERMISSION_PREFIX: &str = "phoenix.";
const CALL: &str = "astral.phoenix.call";
const MAX_PENDING_CALLS: usize = 64;

pub fn module_of_permission(permission: &str) -> Option<&str> {
    permission.strip_prefix(PERMISSION_PREFIX).filter(|module| {
        !module.is_empty() && module.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

fn declares(plugin: &Plugin, module: &str) -> bool {
    plugin.internal
        || plugin
            .package
            .permissions
            .iter()
            .any(|permission| module_of_permission(permission) == Some(module))
}

fn turned_off(plugin: &Plugin, module: &str) -> bool {
    !plugin.internal
        && host::revoked_permissions(plugin.identifier())
            .iter()
            .any(|permission| module_of_permission(permission) == Some(module))
}

fn may_call(plugin: &Plugin, module: &str, method: &str) -> bool {
    declares(plugin, module)
        && !turned_off(plugin, module)
        && (plugin.internal || native_rules::rule(module, method) != Rule::Withheld)
}

pub(super) fn caller(lua: &Lua) -> Result<&'static mut Plugin, String> {
    let plugin = host::plugin_of(lua);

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
        .ok_or_else(|| format!("{CALL}: arguments must be JSON-like"))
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

fn asks_first(
    lua: &Lua,
    plugin: &Plugin,
    name: (&str, &str),
    arguments: &Value,
    body: &str,
) -> Result<bool, String> {
    let mut asks = false;

    for capability in native_rules::needed(lua, plugin, name, arguments, body, CALL)? {
        asks |= lua.require_declared(capability)? == Decision::Ask;
    }

    Ok(asks)
}

pub fn call(lua: &mut Lua) -> Outcome {
    let plugin = caller(lua)?;
    let module = lua.check_text(1)?;
    let method = lua.check_text(2)?;

    if !declares(plugin, &module) {
        return Err(format!(
            "{CALL}: calling {module} needs '{PERMISSION_PREFIX}{module}' in manifest.toml's permissions"
        ));
    }

    if turned_off(plugin, &module) {
        return Err(format!(
            "{CALL}: permission '{PERMISSION_PREFIX}{module}' is turned off"
        ));
    }

    let arguments = arguments_at(lua)?;
    let body = body_at(lua)?;
    let waits = asks_first(lua, plugin, (&module, &method), &arguments, &body)?;

    let call = NativeCall {
        name: format!("{module}.{method}"),
        arguments,
        body,
    };

    let request = match callback_index(lua) {
        Some(index) => Some(keep_callback(lua, plugin, index)?),
        None => None,
    };

    let sent = if waits {
        hold(plugin, request, call)
    } else {
        call.send(request)
    };

    match sent {
        Ok(()) => {
            lua.push_bool(true);
            Ok(1)
        }
        Err(error) => {
            forget_callback(lua, plugin, request);
            push_failure(lua, &error)
        }
    }
}

fn push_failure(lua: &mut Lua, error: &str) -> Outcome {
    lua.push_bool(false);
    lua.push_str(error);

    Ok(2)
}

struct NativeCall {
    name: String,
    arguments: Value,
    body: String,
}

impl NativeCall {
    fn send(&self, request: Option<u64>) -> Result<(), String> {
        let body = self.body.as_bytes();

        match request {
            Some(request) => {
                let answered =
                    Box::new(move |answer: Value| host::complete_phoenix_call(request, Ok(answer)));

                host_send::call_json_answered(&self.name, &self.arguments, body, answered)
            }
            None => host_send::call_json(&self.name, &self.arguments, body),
        }
    }
}

fn hold(plugin: &Plugin, request: Option<u64>, call: NativeCall) -> Result<(), String> {
    let held = permission_prompt::hold(plugin, request.unwrap_or(0), move |allowed| {
        let sent = if allowed {
            call.send(request)
        } else {
            Err("permission denied".to_owned())
        };

        if let (Err(error), Some(request)) = (sent, request) {
            host::complete_phoenix_call(request, Err(error));
        }
    });

    if held {
        Ok(())
    } else {
        Err("too many calls wait for a permission".into())
    }
}

pub(super) fn keep_callback(
    lua: &mut Lua,
    plugin: &mut Plugin,
    index: core::ffi::c_int,
) -> Result<u64, String> {
    if plugin.phoenix_calls.len() >= MAX_PENDING_CALLS {
        return Err(format!("{CALL}: too many calls are waiting for answers"));
    }

    let request = host::next_request();
    let callback = host::Callback::at(lua, plugin, index);
    plugin.phoenix_calls.insert(request, callback);

    Ok(request)
}

fn forget_callback(lua: &mut Lua, plugin: &mut Plugin, request: Option<u64>) {
    if let Some(callback) = request.and_then(|request| plugin.phoenix_calls.remove(&request)) {
        lua.release(callback.reference);
    }
}

pub fn methods(lua: &mut Lua) -> Outcome {
    let plugin = caller(lua)?;
    let filter = lua.opt_text(1, "")?;
    let names: Map<String, Value> = host_names::matching(&filter)
        .into_iter()
        .filter(|(name, _)| {
            let (module, method) = name.split_once('.').unwrap_or((name, ""));
            may_call(plugin, module, method)
        })
        .map(|(name, number)| (name, json!(number)))
        .collect();
    lua.push_json(&Value::Object(names), 0);

    Ok(1)
}
