use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::cursor::{Cursor, MAX_DEPTH};
use super::host_names;
use super::tag::Tag;

const KEPT: usize = 200;
const HEADER: usize = 16;
pub(super) const MAX_TEXT: usize = 512;
const MAX_ANSWER_TEXT: usize = 256 << 10;

static RECORDING: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicU64 = AtomicU64::new(1);
static CALLS: Mutex<VecDeque<Value>> = Mutex::new(VecDeque::new());

pub fn set_recording(recording: bool) {
    RECORDING.store(recording, Ordering::Relaxed);
}

pub fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

pub fn clear() {
    CALLS.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

pub fn since(after: u64) -> Vec<Value> {
    CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|call| call["id"].as_u64().is_some_and(|id| id > after))
        .cloned()
        .collect()
}

#[derive(Clone, Copy)]
pub(super) enum Labels {
    Numbered,
    Plain,
}

fn label(number: u16, names: &[(String, u16)]) -> Value {
    let matching: Vec<&str> = names
        .iter()
        .filter(|(_, candidate)| *candidate == number)
        .map(|(name, _)| name.as_str())
        .collect();

    if matching.is_empty() {
        json!(number)
    } else {
        json!(format!("{number} {}", matching.join("|")))
    }
}

fn field_name(number: u16, names: &[(String, u16)]) -> String {
    let fields: Vec<&str> = names
        .iter()
        .filter(|(name, candidate)| {
            *candidate == number && !name.contains('.') && !name.starts_with('@')
        })
        .map(|(name, _)| name.as_str())
        .collect();

    if fields.is_empty() {
        number.to_string()
    } else {
        fields.join("|")
    }
}

fn key_of(number: u16, names: &[(String, u16)], labels: Labels) -> String {
    match labels {
        Labels::Plain => field_name(number, names),
        Labels::Numbered => {
            let key = label(number, names);
            key.as_str().map_or_else(|| key.to_string(), str::to_owned)
        }
    }
}

pub(super) fn decode(
    cursor: &mut Cursor,
    names: &[(String, u16)],
    depth: u32,
    labels: Labels,
    max_text: usize,
) -> Value {
    if depth > MAX_DEPTH || cursor.failed() {
        return Value::Null;
    }

    let tag = cursor.read8();

    match Tag::parse(tag) {
        Some(Tag::Null) => Value::Null,
        Some(Tag::False) => json!(false),
        Some(Tag::True) => json!(true),
        Some(Tag::Int) => json!(cursor.read32() as i32),
        Some(Tag::Long) => {
            let low = u64::from(cursor.read32());
            let high = u64::from(cursor.read32());
            json!((high << 32 | low) as i64)
        }
        Some(Tag::Double) => {
            let low = u64::from(cursor.read32());
            let high = u64::from(cursor.read32());
            json!(f64::from_bits(high << 32 | low))
        }
        Some(Tag::String) => {
            let length = cursor.read32() as usize;
            let text = cursor.take(length).unwrap_or_default();
            let shown = String::from_utf8_lossy(&text[..text.len().min(max_text)]).into_owned();
            json!(shown)
        }
        Some(Tag::Array) => {
            let count = cursor.read32();
            Value::Array(
                (0..count)
                    .map_while(|_| {
                        (!cursor.failed())
                            .then(|| decode(cursor, names, depth + 1, labels, max_text))
                    })
                    .collect(),
            )
        }
        Some(Tag::Map) => {
            let count = cursor.read32();
            let mut fields = serde_json::Map::new();

            for _ in 0..count {
                if cursor.failed() {
                    break;
                }

                let key = key_of(cursor.read16(), names, labels);
                let value = decode(cursor, names, depth + 1, labels, max_text);
                fields.insert(key, value);
            }

            Value::Object(fields)
        }
        Some(Tag::Object) => {
            let count = cursor.read32();
            let mut fields = serde_json::Map::new();

            for _ in 0..count {
                if cursor.failed() {
                    break;
                }

                let length = cursor.read32() as usize;
                let key =
                    String::from_utf8_lossy(cursor.take(length).unwrap_or_default()).into_owned();
                fields.insert(key, decode(cursor, names, depth + 1, labels, max_text));
            }

            Value::Object(fields)
        }
        _ => {
            cursor.skip_value(tag, depth);
            json!(format!("<tag {tag}>"))
        }
    }
}

pub fn describe(frame: &[u8]) -> Option<Value> {
    if frame.len() < HEADER || frame[0] != 1 {
        return None;
    }

    let names = host_names::matching("");
    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u16::from_le_bytes([frame[4], frame[5]]);
    let arguments_length = u32::from_le_bytes(frame[12..16].try_into().ok()?) as usize;
    let end = HEADER.checked_add(arguments_length)?.min(frame.len());
    let mut cursor = Cursor::new(&frame[..end], HEADER);

    let arguments = if arguments_length == 0 {
        Value::Null
    } else {
        decode(&mut cursor, &names, 0, Labels::Numbered, MAX_TEXT)
    };

    Some(json!({
        "module": label(module, &names),
        "method": label(method, &names),
        "arguments": arguments,
        "body": frame.len() - end,
    }))
}

pub fn tapped_call(frame: &[u8]) -> Option<(u16, u16, Value)> {
    if frame.len() < HEADER || frame[0] != 1 {
        return None;
    }

    let names = host_names::matching("");
    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u16::from_le_bytes([frame[4], frame[5]]);
    let arguments_length = u32::from_le_bytes(frame[12..16].try_into().ok()?) as usize;
    let end = HEADER.checked_add(arguments_length)?.min(frame.len());
    let mut cursor = Cursor::new(&frame[..end], HEADER);
    let arguments = if arguments_length == 0 {
        Value::Null
    } else {
        decode(&mut cursor, &names, 0, Labels::Plain, MAX_TEXT)
    };

    Some((module, method, arguments))
}

pub fn event_arguments(frame: &[u8]) -> Option<Value> {
    let length = u32::from_le_bytes(frame.get(12..HEADER)?.try_into().ok()?) as usize;
    let end = HEADER.checked_add(length)?.min(frame.len());

    if length == 0 {
        return Some(Value::Null);
    }

    Some(decode(
        &mut Cursor::new(&frame[..end], HEADER),
        &host_names::matching(""),
        0,
        Labels::Plain,
        MAX_TEXT,
    ))
}

pub fn record(frame: &[u8], origin: &str) {
    if !recording() {
        return;
    }

    let Some(mut call) = describe(frame) else {
        return;
    };

    call["id"] = json!(NEXT.fetch_add(1, Ordering::Relaxed));
    call["origin"] = json!(origin);
    let mut calls = CALLS.lock().unwrap_or_else(PoisonError::into_inner);

    if calls.len() == KEPT {
        calls.pop_front();
    }

    calls.push_back(call);
}

pub fn decode_answer(bytes: &[u8]) -> Value {
    if bytes.is_empty() {
        return Value::Null;
    }

    let names = host_names::matching("");
    decode(
        &mut Cursor::new(bytes, 0),
        &names,
        0,
        Labels::Plain,
        MAX_ANSWER_TEXT,
    )
}
