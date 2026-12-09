use crate::handle::Lua;
use core::ffi::c_int;

use serde_json::Value;

use crate::api::{self as lua, LuaState};
use crate::host::api::{Outcome, check_integer, check_text, check_type};
use crate::host::{self as host, Plugin};
use crate::json::{MAXIMUM_TABLE_DEPTH, push_json_protected, to_json};

const MAX_TOPIC_BYTES: usize = 128;
const MAX_SUBSCRIPTIONS: usize = 32;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

pub struct Subscription {
    pub topic: String,
    pub reference: c_int,
}

fn me(state: *mut LuaState) -> &'static mut Plugin {
    unsafe { &mut *host::plugin_of(state) }
}

unsafe fn check_topic(state: *mut LuaState, name: &str) -> Result<String, String> {
    let topic = unsafe { check_text(state, 1) }?;

    if topic.is_empty() || topic.len() > MAX_TOPIC_BYTES {
        return Err(format!(
            "astral.bus.{name}: topics are 1 to {MAX_TOPIC_BYTES} bytes"
        ));
    }

    Ok(topic)
}

pub fn subscribe(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let topic = unsafe { check_topic(state, "on") }?;
    unsafe { check_type(state, 2, lua::TFUNCTION) }?;
    let plugin = me(state);

    if plugin.bus_subscriptions.len() >= MAX_SUBSCRIPTIONS {
        return Err(format!(
            "astral.bus.on: at most {MAX_SUBSCRIPTIONS} subscriptions per plugin"
        ));
    }

    let subscription = host::next_request();

    let reference = unsafe {
        lua::lua_pushvalue(state, 2);
        lua::reference(state)
    };

    plugin
        .bus_subscriptions
        .insert(subscription, Subscription { topic, reference });
    unsafe { lua::lua_pushinteger(state, subscription as i64) };

    Ok(1)
}

pub fn unsubscribe(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let value = unsafe { check_integer(state, 1) }?;
    let removed = u64::try_from(value)
        .ok()
        .and_then(|subscription| me(state).bus_subscriptions.remove(&subscription));

    if let Some(subscription) = &removed {
        unsafe { lua::release(state, subscription.reference) };
    }

    unsafe { lua::lua_pushboolean(state, c_int::from(removed.is_some())) };

    Ok(1)
}

pub fn emit(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let topic = unsafe { check_topic(state, "emit") }?;

    let payload = if unsafe { lua::lua_gettop(state) } >= 2 {
        unsafe { to_json(state, 2, MAXIMUM_TABLE_DEPTH) }
            .ok_or("astral.bus.emit: the payload must be JSON-compatible")?
    } else {
        Value::Null
    };

    if payload.to_string().len() > MAX_PAYLOAD_BYTES {
        return Err(format!(
            "astral.bus.emit: payloads are at most {MAX_PAYLOAD_BYTES} bytes"
        ));
    }

    let sender = me(state).identifier().to_owned();
    crate::support::executor::spawn(move || deliver(&topic, &payload, &sender));

    Ok(0)
}

fn listeners(plugin: *mut Plugin, topic: &str) -> Vec<c_int> {
    unsafe { &*plugin }
        .bus_subscriptions
        .values()
        .filter(|subscription| subscription.topic == topic)
        .map(|subscription| subscription.reference)
        .collect()
}

pub fn deliver(topic: &str, payload: &Value, sender: &str) {
    let _held = host::lock();

    for plugin in host::plugins() {
        for reference in listeners(plugin, topic) {
            if !unsafe { (*plugin).running() } {
                break;
            }

            let state = unsafe { host::push_callback(plugin, reference, false) };

            if !unsafe { push_json_protected(state, payload, 0) } {
                unsafe { lua::pop(state, 1) };
                continue;
            }

            unsafe { lua::push_str(state, sender) };

            if !host::call_or_stop(plugin, 2, 0, "bus") {
                break;
            }
        }
    }
}
