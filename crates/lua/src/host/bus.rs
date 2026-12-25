use std::sync::Arc;

use super::events::having;
use crate::handle::Lua;
use core::ffi::c_int;

use serde_json::Value;

use crate::api as lua;
use crate::host::api::Outcome;
use crate::host::{self as host, Plugin};

const MAX_TOPIC_BYTES: usize = 128;
const MAX_SUBSCRIPTIONS: usize = 32;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

pub struct Subscription {
    pub topic: String,
    pub reference: c_int,
}

struct Message {
    topic: String,
    payload: Value,
    sender: String,
}

fn me(lua: &mut Lua) -> Result<&mut Plugin, String> {
    lua.plugin_mut()
        .ok_or_else(|| "astral.bus: called outside a plugin".to_owned())
}

fn check_topic(lua: &Lua, name: &str) -> Result<String, String> {
    let topic = lua.check_text(1)?;

    if topic.is_empty() || topic.len() > MAX_TOPIC_BYTES {
        return Err(format!(
            "astral.bus.{name}: topics are 1 to {MAX_TOPIC_BYTES} bytes"
        ));
    }

    Ok(topic)
}

pub fn subscribe(lua: &mut Lua) -> Outcome {
    let topic = check_topic(lua, "on")?;
    lua.check_type(2, lua::Type::Function)?;

    if me(lua)?.bus_subscriptions.len() >= MAX_SUBSCRIPTIONS {
        return Err(format!(
            "astral.bus.on: at most {MAX_SUBSCRIPTIONS} subscriptions per plugin"
        ));
    }

    let subscription = host::next_request();
    let reference = lua.reference_at(2);

    me(lua)?
        .bus_subscriptions
        .insert(subscription, Subscription { topic, reference });
    lua.push_integer(subscription as i64);

    Ok(1)
}

pub fn unsubscribe(lua: &mut Lua) -> Outcome {
    let value = lua.check_integer(1)?;

    let removed = match u64::try_from(value) {
        Ok(subscription) => me(lua)?.bus_subscriptions.remove(&subscription),
        Err(_) => None,
    };

    if let Some(subscription) = &removed {
        lua.release(subscription.reference);
    }

    lua.push_bool(removed.is_some());

    Ok(1)
}

pub fn emit(lua: &mut Lua) -> Outcome {
    let topic = check_topic(lua, "emit")?;

    let payload = if lua.top() >= 2 {
        lua.to_json(2, 0)
            .ok_or("astral.bus.emit: the payload must be JSON-compatible")?
    } else {
        Value::Null
    };

    if crate::json::encoded_length(&payload) > MAX_PAYLOAD_BYTES {
        return Err(format!(
            "astral.bus.emit: payloads are at most {MAX_PAYLOAD_BYTES} bytes"
        ));
    }

    let sender = me(lua)?.identifier().to_owned();
    queue(&topic, payload, &sender);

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

fn subscribed(plugin: &Plugin, topic: &str) -> bool {
    plugin
        .bus_subscriptions
        .values()
        .any(|subscription| subscription.topic == topic)
}

fn queue(topic: &str, payload: Value, sender: &str) {
    let message = Arc::new(Message {
        topic: topic.to_owned(),
        payload,
        sender: sender.to_owned(),
    });

    for plugin in having(|plugin| subscribed(plugin, topic)) {
        let receiver = unsafe { (*plugin).identifier() }.to_owned();
        let message = Arc::clone(&message);
        crate::support::executor::spawn_in_order(format!("bus/{receiver}"), move || {
            deliver(&receiver, &message);
        });
    }
}

fn deliver(receiver: &str, message: &Message) {
    let _held = host::lock();

    let Some(plugin) = host::find(receiver).filter(|plugin| unsafe { (**plugin).running() }) else {
        return;
    };

    for reference in listeners(plugin, &message.topic) {
        if !unsafe { (*plugin).running() } {
            return;
        }

        let Some(mut lua) = (unsafe { host::push_callback(plugin, reference, false) }) else {
            return;
        };

        if !lua.push_json_protected(&message.payload, 0) {
            lua.pop(1);
            continue;
        }

        lua.push_str(&message.sender);

        if !host::call_or_stop(plugin, 2, 0, "bus") {
            return;
        }
    }
}
