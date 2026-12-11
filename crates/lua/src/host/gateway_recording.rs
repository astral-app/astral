use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use serde_json::{Map, Value, json};

const MAX_EVENTS: usize = 400;
const MAX_EVENT_BYTES: usize = 64 * 1024;
const FIRST_ID: u64 = 1_000_000_000_000_000_000;
const SKIPPED_TYPES: [&str; 3] = ["READY", "READY_SUPPLEMENTAL", "SESSIONS_REPLACE"];
const DROPPED_KEYS: [&str; 6] = [
    "token",
    "session_id",
    "email",
    "phone",
    "nonce",
    "analytics_token",
];
const KEPT_KEYS: [&str; 6] = [
    "status",
    "type",
    "locale",
    "format_type",
    "mime_type",
    "content_type",
];
const NAMED_KEYS: [&str; 6] = [
    "content",
    "username",
    "global_name",
    "nick",
    "name",
    "topic",
];

struct Recorded {
    after: u128,
    kind: String,
    data: Value,
}

struct Recording {
    started: Instant,
    events: Vec<Recorded>,
}

static RECORDING: AtomicBool = AtomicBool::new(false);
static EVENTS: Mutex<Option<Recording>> = Mutex::new(None);

fn events() -> std::sync::MutexGuard<'static, Option<Recording>> {
    EVENTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn start() {
    *events() = Some(Recording {
        started: Instant::now(),
        events: Vec::new(),
    });
    RECORDING.store(true, Ordering::Release);
}

pub fn stop() -> Value {
    RECORDING.store(false, Ordering::Release);
    let recording = events().take();
    let recorded = recording
        .map(|recording| recording.events)
        .unwrap_or_default();
    let mut ids = HashMap::new();

    recorded
        .into_iter()
        .map(|event| {
            json!({
                "after": event.after,
                "type": event.kind,
                "data": sanitize(&event.data, "", &mut ids),
            })
        })
        .collect()
}

pub fn note(message: &[u8]) {
    if !RECORDING.load(Ordering::Acquire) || message.len() > MAX_EVENT_BYTES {
        return;
    }

    let Ok(envelope) = serde_json::from_slice::<Value>(message) else {
        return;
    };

    let Some(kind) = envelope.get("t").and_then(Value::as_str) else {
        return;
    };

    if SKIPPED_TYPES.contains(&kind) {
        return;
    }

    let mut guard = events();

    let Some(recording) = guard
        .as_mut()
        .filter(|recording| recording.events.len() < MAX_EVENTS)
    else {
        return;
    };

    recording.events.push(Recorded {
        after: recording.started.elapsed().as_millis(),
        kind: kind.to_owned(),
        data: envelope.get("d").cloned().unwrap_or(Value::Null),
    });
}

fn snowflake(text: &str) -> bool {
    (15..=21).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn timestamp(text: &str) -> bool {
    text.len() >= 20
        && text.as_bytes().get(4) == Some(&b'-')
        && text.as_bytes().get(10) == Some(&b'T')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || b"-:T.+Z".contains(&byte))
}

fn placeholder_id(text: &str, ids: &mut HashMap<String, u64>) -> String {
    let next = FIRST_ID + ids.len() as u64 + 1;

    ids.entry(text.to_owned()).or_insert(next).to_string()
}

fn sanitize_text(text: &str, key: &str, ids: &mut HashMap<String, u64>) -> Value {
    if snowflake(text) {
        return json!(placeholder_id(text, ids));
    }

    let emoji = key == "name" && !text.bytes().any(|byte| byte.is_ascii_alphanumeric());

    if timestamp(text) || emoji || KEPT_KEYS.contains(&key) {
        return json!(text);
    }

    if NAMED_KEYS.contains(&key) {
        return json!(format!("{key} {}", text.chars().count()));
    }

    Value::Null
}

pub fn sanitize(value: &Value, key: &str, ids: &mut HashMap<String, u64>) -> Value {
    match value {
        Value::String(text) => sanitize_text(text, key, ids),
        Value::Array(items) => items.iter().map(|item| sanitize(item, key, ids)).collect(),
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, _)| !DROPPED_KEYS.contains(&name.as_str()))
            .map(|(name, field)| (name.clone(), sanitize(field, name, ids)))
            .collect::<Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}
