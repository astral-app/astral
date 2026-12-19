use core::ffi::c_int;
use std::cell::Cell;

use serde_json::Value;

use crate::api as lua;
use crate::api::LuaState;
use crate::handle::Lua;
use crate::host::api::{Outcome, guarded};
use crate::host::{self as host, Plugin};
use crate::json::MAXIMUM_TABLE_DEPTH;
use crate::plugins::package::{api_name, api_satisfies};

const MAX_CALL_DEPTH: u32 = 4;
const PROXY_UPVALUES: c_int = 4;

thread_local! {
    static CALL_DEPTH: Cell<u32> = const { Cell::new(0) };
}

fn me(lua: &mut Lua) -> Result<&mut Plugin, String> {
    lua.plugin_mut()
        .ok_or_else(|| "astral.plugins: called outside a plugin".to_owned())
}

fn check_spec(lua: &Lua, name: &str) -> Result<String, String> {
    let spec = lua.check_text(1)?;

    if api_name(&spec).is_none() {
        return Err(format!(
            "astral.plugins.{name}: \"{spec}\" is not an api name like \"name@1\" or \"name@1.2\""
        ));
    }

    Ok(spec)
}

fn declared(list: &[String], spec: &str) -> Option<String> {
    let wanted = api_name(spec)?;
    list.iter()
        .find(|entry| {
            api_name(entry)
                .is_some_and(|entry| entry.name == wanted.name && entry.major == wanted.major)
        })
        .cloned()
}

pub fn provider_of(spec: &str) -> Option<*mut Plugin> {
    host::plugins().into_iter().find(|plugin| {
        let plugin = unsafe { &**plugin };
        plugin.enabled
            && plugin
                .package
                .provides
                .iter()
                .any(|provided| api_satisfies(provided, spec))
    })
}

pub fn missing_api(plugin: &Plugin) -> Option<String> {
    plugin
        .package
        .uses
        .iter()
        .find(|spec| provider_of(spec).is_none())
        .cloned()
}

pub fn expose(lua: &mut Lua) -> Outcome {
    let spec = check_spec(lua, "expose")?;
    lua.check_type(2, lua::TTABLE)?;

    let Some(provided) = declared(&me(lua)?.package.provides, &spec) else {
        return Err(format!(
            "astral.plugins.expose: add [provides] api = \"{spec}\" to the manifest first"
        ));
    };

    let reference = lua.reference_at(2);

    if let Some(previous) = me(lua)?.exposed_apis.insert(provided, reference) {
        lua.release(previous);
    }

    Ok(0)
}

fn running_provider(spec: &str) -> Result<*mut Plugin, String> {
    let provider = provider_of(spec)
        .ok_or_else(|| format!("astral.plugins.use: no enabled plugin provides {spec}"))?;

    if unsafe { !(*provider).running() } && !host::start_plugin(provider) {
        return Err(format!(
            "astral.plugins.use: {} provides {spec} but could not start",
            unsafe { (*provider).identifier() }
        ));
    }

    Ok(provider)
}

fn exposed_reference(provider: *mut Plugin, spec: &str) -> Option<(String, c_int)> {
    let provider = unsafe { &*provider };
    let provided = declared(&provider.package.provides, spec)?;
    let reference = *provider.exposed_apis.get(&provided)?;

    Some((provided, reference))
}

fn method_names(provider: *mut Plugin, reference: c_int) -> Vec<String> {
    let mut lua = unsafe { Lua::from_raw((*provider).state()) };
    let top = lua.top();
    lua.push_reference(reference);
    lua.push_nil();
    let mut names = Vec::new();

    while lua.next(-2) {
        if lua.kind(-2) == lua::TSTRING && lua.is_function(-1) {
            names.extend(lua.check_text(-2).ok());
        }

        lua.pop(1);
    }

    lua.set_top(top);
    names.sort();
    names
}

pub fn use_api(lua: &mut Lua) -> Outcome {
    let spec = check_spec(lua, "use")?;
    let consumer: *mut Plugin = me(lua)?;

    if declared(&unsafe { &*consumer }.package.uses, &spec).is_none() {
        return Err(format!(
            "astral.plugins.use: add [uses] api = \"{spec}\" to the manifest first"
        ));
    }

    let provider = running_provider(&spec)?;

    if core::ptr::eq(provider, consumer) {
        return Err(format!(
            "astral.plugins.use: {spec} is this plugin's own api"
        ));
    }

    let (provided, reference) = exposed_reference(provider, &spec).ok_or_else(|| {
        format!(
            "astral.plugins.use: {} has not called astral.plugins.expose(\"{spec}\", ...) yet",
            unsafe { (*provider).identifier() }
        )
    })?;
    let identifier = unsafe { (*provider).identifier() }.to_owned();
    let names = method_names(provider, reference);

    lua.create_table(0, i32::try_from(names.len()).unwrap_or(0));

    for name in &names {
        lua.push_plugin_pointer(consumer);
        lua.push_str(&identifier);
        lua.push_str(&provided);
        lua.push_str(name);
        lua.push_closure(proxy, PROXY_UPVALUES);
        lua.set_field(-2, name);
    }

    Ok(1)
}

fn arguments(lua: &mut Lua, label: &str) -> Result<Vec<Value>, String> {
    (1..=lua.top())
        .map(|index| {
            if lua.is_none_or_nil(index) {
                return Ok(Value::Null);
            }

            lua.to_json(index, MAXIMUM_TABLE_DEPTH)
                .ok_or_else(|| format!("{label}: argument {index} is not JSON-compatible"))
        })
        .collect()
}

fn call_provider(
    provider: *mut Plugin,
    reference: c_int,
    method: &str,
    values: &[Value],
    label: &str,
) -> Result<Option<Value>, String> {
    let mut lua = unsafe { Lua::from_raw((*provider).state()) };
    let top = lua.top();
    lua.push_reference(reference);
    lua.get_field(-1, method);
    lua.remove(-2);

    if !lua.is_function(-1) {
        lua.set_top(top);
        return Err(format!("{label}: the provider no longer has this method"));
    }

    for value in values {
        if !lua.push_json_protected(value, 0) {
            lua.set_top(top);
            return Err(format!("{label}: an argument could not be passed on"));
        }
    }

    let count = i32::try_from(values.len()).unwrap_or(0);

    if !host::call(provider, count, 1, "api") {
        lua.set_top(top);
        return Err(format!("{label} failed in {}", unsafe {
            (*provider).identifier()
        }));
    }

    let reply = (!lua.is_none_or_nil(-1))
        .then(|| lua.to_json(-1, MAXIMUM_TABLE_DEPTH))
        .flatten();
    lua.set_top(top);

    Ok(reply)
}

unsafe extern "C" fn proxy(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, call) }
}

fn call(lua: &mut Lua) -> Outcome {
    let identifier = lua.check_text(lua::upvalue_index(2))?;
    let provided = lua.check_text(lua::upvalue_index(3))?;
    let method = lua.check_text(lua::upvalue_index(4))?;
    let label = format!("{provided}.{method}");
    let values = arguments(lua, &label)?;
    let depth = CALL_DEPTH.get();

    if depth >= MAX_CALL_DEPTH {
        return Err(format!(
            "{label}: plugin api calls nest more than {MAX_CALL_DEPTH} deep"
        ));
    }

    let provider = host::find(&identifier)
        .filter(|provider| unsafe { (**provider).running() })
        .ok_or_else(|| format!("{label}: {identifier} is not running"))?;
    let reference = unsafe { (*provider).exposed_apis.get(&provided).copied() }
        .ok_or_else(|| format!("{label}: {identifier} no longer exposes {provided}"))?;

    CALL_DEPTH.set(depth + 1);
    let reply = call_provider(provider, reference, &method, &values, &label);
    CALL_DEPTH.set(depth);

    match reply? {
        Some(reply) => lua.push_json(&reply, 0),
        None => lua.push_nil(),
    }

    Ok(1)
}
