use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::api as lua;
use crate::enums::Event;
use crate::handle::Lua;
use crate::host::send_budget::Budget;
use crate::host::{self as host, Plugin};

const IDENTIFY: i64 = 2;
const PRESENCE: i64 = 3;
const RESUME: i64 = 6;

const HEARTBEAT: i64 = 1;
const MAX_FRAME_BYTES: usize = 15 * 1024;

const LATE_PRESENCE: &str = "a plugin's newest status waits: plugins sent too many";
const DROPPED_FRAME: &str = "a plugin's gateway frame was dropped: plugins sent too many";

enum Presence {
    Discord,
    Plugin(String),
}

static BUDGET: Mutex<Budget> = Mutex::new(Budget::new());
static WAITING_PRESENCE: Mutex<Option<Presence>> = Mutex::new(None);
static LAST_PRESENCE: Mutex<Option<Value>> = Mutex::new(None);
static SENT_BY_PLUGINS: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Keep,
    Replace(Value),
    Drop,
}

fn remember_presence(presence: &Value) {
    if presence.is_object() {
        *LAST_PRESENCE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(presence.clone());
    }
}

pub fn last_presence() -> Option<Value> {
    LAST_PRESENCE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn wanted_by(plugin: *mut Plugin, event: Event, op: &str) -> Vec<i32> {
    let plugin = unsafe { &*plugin };

    if !plugin.running() {
        return Vec::new();
    }

    plugin
        .event_callbacks
        .values()
        .filter(|callback| {
            callback.event == event && (callback.types.is_empty() || callback.types.contains(op))
        })
        .map(|callback| callback.reference)
        .collect()
}

pub(crate) fn has_subscribers(event: Event) -> bool {
    if !host::listening(event) {
        return false;
    }

    let _held = host::lock();

    host::any_listening(event, Plugin::running)
}

fn run_subscribers(op: i64, data: Value) -> Outcome {
    run_event_subscribers(Event::GatewaySend, op, data)
}

pub(crate) fn run_event_subscribers(event: Event, op: i64, data: Value) -> Outcome {
    if !host::listening(event) {
        return Outcome::Keep;
    }

    let name = op.to_string();
    let mut current = data;
    let mut changed = false;
    let mut replaced_by: Option<String> = None;
    let _held = host::lock();

    for plugin in host::listening_plugins(event) {
        if !host::scopes::allows_payload(unsafe { (*plugin).identifier() }, &current) {
            continue;
        }

        for reference in wanted_by(plugin, event, &name) {
            let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
            let top = lua.top();
            lua.push_reference(reference);
            lua.create_table(0, 2);
            lua.push_integer(op);
            lua.set_field(-2, "op");

            if !lua.push_json_protected(&current, 0) {
                lua.set_top(top);
                continue;
            }

            lua.set_field(-2, "data");

            if !host::call_or_stop(plugin, 1, 1, event.value()) {
                break;
            }

            let identifier = unsafe { (*plugin).identifier() };

            if lua.kind(-1) == lua::Type::Boolean && !lua.to_bool(-1) {
                lua.set_top(top);

                if let Some(earlier) = &replaced_by {
                    crate::host::conflicts::record(
                        earlier,
                        identifier,
                        &format!("{} op {op}", event.value()),
                    );
                }

                return Outcome::Drop;
            }

            if lua.is_table(-1)
                && let Some(mut replaced) = lua.to_json(-1, 0)
            {
                crate::json::restore_shape(&current, &mut replaced);
                current = replaced;
                changed = true;
                replaced_by = Some(identifier.to_owned());
            }

            lua.set_top(top);
        }
    }

    if changed {
        Outcome::Replace(current)
    } else {
        Outcome::Keep
    }
}

fn sent_by_plugin(message: &[u8]) -> bool {
    let mut sent = SENT_BY_PLUGINS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    let Some(position) = sent.iter().position(|frame| frame.as_bytes() == message) else {
        return false;
    };

    sent.remove(position);

    true
}

pub fn process_outgoing_gateway(message: &[u8]) -> Option<String> {
    if sent_by_plugin(message) {
        return None;
    }

    let mut frame: Value = serde_json::from_slice(message)
        .ok()
        .filter(Value::is_object)?;
    astral_discord::session_credentials::remember_from_frame(&frame);
    let op = frame.get("op").and_then(Value::as_i64)?;

    match op {
        RESUME => None,
        IDENTIFY => {
            let presence = frame.pointer("/d/presence")?.clone();
            remember_presence(&presence);

            let Outcome::Replace(replaced) = run_subscribers(PRESENCE, presence) else {
                return None;
            };

            frame["d"]["presence"] = replaced;
            Some(frame.to_string())
        }
        _ => {
            let data = frame.get("d").cloned().unwrap_or(Value::Null);

            if op == PRESENCE {
                remember_presence(&data);
            }

            match run_subscribers(op, data) {
                Outcome::Keep => None,
                Outcome::Drop => Some(String::new()),
                Outcome::Replace(replaced) => {
                    frame["d"] = replaced;
                    Some(frame.to_string())
                }
            }
        }
    }
}

fn budget() -> MutexGuard<'static, Budget> {
    BUDGET.lock().unwrap_or_else(PoisonError::into_inner)
}

fn waiting_presence() -> MutexGuard<'static, Option<Presence>> {
    WAITING_PRESENCE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn log_limit(line: &str) {
    crate::support::log::log(crate::support::log::INFO, "gateway", line);
}

fn send_presence(presence: Presence) -> bool {
    match presence {
        Presence::Discord => resend_now(),
        Presence::Plugin(frame) => send_now(frame),
    }
}

/// Sends a presence now, or the newest one as soon as plugins may send again.
fn offer_presence(presence: Presence) -> bool {
    let mut waiting = waiting_presence();

    if waiting.is_some() {
        *waiting = Some(presence);
        return true;
    }

    let taken = budget().take_presence(Instant::now());

    match taken {
        Ok(()) => {
            drop(waiting);
            send_presence(presence)
        }
        Err(wait) => {
            *waiting = Some(presence);
            drop(waiting);
            log_limit(LATE_PRESENCE);
            send_waiting_presence_after(wait);
            true
        }
    }
}

fn send_waiting_presence_after(wait: Duration) {
    crate::support::executor::after(wait, || {
        let presence = waiting_presence().take();

        if let Some(presence) = presence {
            offer_presence(presence);
        }
    });
}

pub fn resend_presence() -> bool {
    last_presence().is_some() && offer_presence(Presence::Discord)
}

fn resend_now() -> bool {
    let Some(presence) = last_presence() else {
        return false;
    };

    let frame = json!({"op": PRESENCE, "d": presence}).to_string();

    host::platform_flag(crate::host::platform_call::Call::SendGateway { frame: &frame })
}

pub fn send(op: i64, data: &Value) -> Result<bool, String> {
    if matches!(op, HEARTBEAT | IDENTIFY | RESUME) {
        return Err(format!(
            "astral.gateway.send: op {op} belongs to Discord's connection"
        ));
    }

    let frame = json!({"op": op, "d": data}).to_string();

    if frame.len() > MAX_FRAME_BYTES {
        return Err("astral.gateway.send: frames are at most 15 KiB".into());
    }

    if op == PRESENCE {
        return Ok(offer_presence(Presence::Plugin(frame)));
    }

    let taken = budget().take(Instant::now());

    if taken.is_err() {
        log_limit(DROPPED_FRAME);
        return Ok(false);
    }

    Ok(send_now(frame))
}

fn send_now(frame: String) -> bool {
    SENT_BY_PLUGINS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(frame.clone());
    let sent = host::platform_flag(crate::host::platform_call::Call::SendGateway { frame: &frame });

    if !sent {
        sent_by_plugin(frame.as_bytes());
    }

    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identify_presence_is_remembered_without_subscribers() {
        let identify = br#"{"op":2,"d":{"token":"secret","presence":{"status":"online","activities":[],"since":0,"afk":false}}}"#;
        assert_eq!(process_outgoing_gateway(identify), None);
        assert_eq!(
            last_presence().and_then(|presence| presence["status"].as_str().map(str::to_owned)),
            Some("online".into())
        );
    }

    #[test]
    fn connection_ops_cannot_be_sent() {
        assert!(send(2, &json!({})).is_err());
        assert!(send(6, &json!({})).is_err());
        assert!(send(1, &json!(1)).is_err());
    }

    #[test]
    fn a_frame_a_plugin_sent_skips_the_filter_once() {
        let frame = json!({"op": 4, "d": {"channel_id": "1"}}).to_string();
        SENT_BY_PLUGINS.lock().unwrap().push(frame.clone());
        assert!(sent_by_plugin(frame.as_bytes()));
        assert!(!sent_by_plugin(frame.as_bytes()));
    }

    #[test]
    fn resume_and_garbage_pass_through() {
        assert_eq!(
            process_outgoing_gateway(br#"{"op":6,"d":{"token":"secret"}}"#),
            None
        );
        assert_eq!(process_outgoing_gateway(b"not json"), None);
        assert_eq!(process_outgoing_gateway(br#"{"op":1,"d":42}"#), None);
    }
}
