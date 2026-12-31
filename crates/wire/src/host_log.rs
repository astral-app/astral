use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::cursor::{Cursor, MAX_DEPTH};
use super::host_names;
use super::tag::Tag;

const KEPT: usize = 200;
const HEADER: usize = 16;
const ANSWER_KIND: u8 = 2;
const MAX_TEXT: usize = 512;
const HIDDEN: &str = "<hidden>";
const METHOD_FIELD: &str = "method";
const ADDRESS_FIELD: &str = "url";
const LONGEST_SHOWN_PART: usize = 32;
const MAX_HEARD_TEXT: usize = 64 << 10;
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
enum Labels {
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

/// How much of each text is kept, and whether one was longer.
struct Texts {
    most: usize,
    shortened: bool,
}

impl Texts {
    fn up_to(most: usize) -> Self {
        Self {
            most,
            shortened: false,
        }
    }

    fn take(&mut self, text: &[u8]) -> String {
        if text.len() <= self.most {
            return String::from_utf8_lossy(text).into_owned();
        }

        self.shortened = true;
        let mut end = self.most;

        while end > 0 && text[end] & 0b1100_0000 == 0b1000_0000 {
            end -= 1;
        }

        String::from_utf8_lossy(&text[..end]).into_owned()
    }
}

/// What an addon hears of a call or an event, with a mark when a text was too long to pass whole.
#[derive(Debug, PartialEq)]
pub struct Heard {
    pub arguments: Value,
    pub shortened: bool,
}

pub(super) fn heard(bytes: &[u8], start: usize, names: &[(String, u16)]) -> Heard {
    let mut texts = Texts::up_to(MAX_HEARD_TEXT);

    let arguments = if start >= bytes.len() {
        Value::Null
    } else {
        decode(
            &mut Cursor::new(bytes, start),
            names,
            0,
            Labels::Plain,
            &mut texts,
        )
    };

    Heard {
        arguments,
        shortened: texts.shortened,
    }
}

fn decode(
    cursor: &mut Cursor,
    names: &[(String, u16)],
    depth: u32,
    labels: Labels,
    texts: &mut Texts,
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
            json!(texts.take(text))
        }
        Some(Tag::Array) => {
            let count = cursor.read32();
            Value::Array(
                (0..count)
                    .map_while(|_| {
                        (!cursor.failed()).then(|| decode(cursor, names, depth + 1, labels, texts))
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
                let value = decode(cursor, names, depth + 1, labels, texts);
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
                fields.insert(key, decode(cursor, names, depth + 1, labels, texts));
            }

            Value::Object(fields)
        }
        _ => {
            cursor.skip_value(tag, depth);
            json!(format!("<tag {tag}>"))
        }
    }
}

fn shown_address(address: &str) -> String {
    let path = address.split(['?', '#']).next().unwrap_or_default();

    path.split('/')
        .map(|part| {
            if part.len() > LONGEST_SHOWN_PART {
                HIDDEN
            } else {
                part
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Hides every text except a request's method and address, which hold no login by themselves.
fn hide_texts(value: &mut Value, field: Option<&str>) {
    match value {
        Value::String(text) => match field {
            Some(METHOD_FIELD) => {}
            Some(ADDRESS_FIELD) => *text = shown_address(text),
            _ => HIDDEN.clone_into(text),
        },
        Value::Array(values) => {
            for value in values {
                hide_texts(value, None);
            }
        }
        Value::Object(fields) => {
            for (key, value) in fields {
                let field = key.split_once(' ').map(|(_, name)| name);
                hide_texts(value, field);
            }
        }
        _ => {}
    }
}

/// A call to Phoenix's host for a developer to read. Modules that can carry a login, a payment or
/// private data show the shape of their arguments only.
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

    let mut arguments = if arguments_length == 0 {
        Value::Null
    } else {
        decode(
            &mut cursor,
            &names,
            0,
            Labels::Numbered,
            &mut Texts::up_to(MAX_TEXT),
        )
    };

    if super::host_taps::open_module(module).is_none() {
        hide_texts(&mut arguments, None);
    }

    Some(json!({
        "module": label(module, &names),
        "method": label(method, &names),
        "arguments": arguments,
        "body": frame.len() - end,
    }))
}

pub fn event_arguments(frame: &[u8]) -> Option<Heard> {
    let length = u32::from_le_bytes(frame.get(12..HEADER)?.try_into().ok()?) as usize;
    let end = HEADER.checked_add(length)?.min(frame.len());

    Some(heard(&frame[..end], HEADER, &host_names::matching("")))
}

pub fn tapped_call(frame: &[u8]) -> Option<(u16, u16, Heard)> {
    if frame.first() != Some(&1) {
        return None;
    }

    let heard = event_arguments(frame)?;
    let module = u16::from_le_bytes([frame[2], frame[3]]);
    let method = u16::from_le_bytes([frame[4], frame[5]]);

    Some((module, method, heard))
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
    decode_answer_with_body(bytes).0
}

/// The value and the raw bytes in an answer that comes in a frame of its own, as Phoenix sends them.
fn framed_answer(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    if bytes.first() != Some(&ANSWER_KIND) || bytes.get(1) != Some(&0) {
        return None;
    }

    let length = u32::from_le_bytes(bytes.get(12..HEADER)?.try_into().ok()?) as usize;

    bytes.get(HEADER..)?.split_at_checked(length)
}

/// An answer and the raw bytes behind it, such as a stored value.
pub fn decode_answer_with_body(bytes: &[u8]) -> (Value, &[u8]) {
    if let Some((value, body)) = framed_answer(bytes) {
        return (decode_value(value).0, body);
    }

    decode_value(bytes)
}

fn decode_value(bytes: &[u8]) -> (Value, &[u8]) {
    if bytes.is_empty() {
        return (Value::Null, bytes);
    }

    let names = host_names::matching("");
    let mut cursor = Cursor::new(bytes, 0);
    let answer = decode(
        &mut cursor,
        &names,
        0,
        Labels::Plain,
        &mut Texts::up_to(MAX_ANSWER_TEXT),
    );

    (answer, bytes.get(cursor.offset()..).unwrap_or_default())
}
