mod schema;
mod write;

use serde_json::{Map, Number, Value};

use crate::protobuf::{
    Field, WIRE_TYPE_FIXED32, WIRE_TYPE_FIXED64, WIRE_TYPE_LENGTH_DELIMITED, WIRE_TYPE_VARINT,
    read_field, read_varint, varint_at_path,
};

pub use write::changes;

const DATA_VERSION_PATH: [u32; 2] = [1, 3];
const MAP_KEY: u32 = 1;
const MAP_VALUE: u32 = 2;
const WRAPPED_VALUE: u32 = 1;

#[derive(Clone, Copy)]
enum Kind {
    Flag,
    Integer,
    Id,
    Fixed,
    Snowflake,
    Float,
    Text,
    Message(&'static [Entry]),
}

#[derive(Clone, Copy)]
enum Shape {
    One,
    Wrapped,
    Many,
    Map(Kind),
}

struct Entry {
    number: u32,
    name: &'static str,
    shape: Shape,
    kind: Kind,
}

const fn one(number: u32, name: &'static str, kind: Kind) -> Entry {
    entry(number, name, Shape::One, kind)
}

const fn wrapped(number: u32, name: &'static str, kind: Kind) -> Entry {
    entry(number, name, Shape::Wrapped, kind)
}

const fn many(number: u32, name: &'static str, kind: Kind) -> Entry {
    entry(number, name, Shape::Many, kind)
}

const fn map(number: u32, name: &'static str, key: Kind, kind: Kind) -> Entry {
    entry(number, name, Shape::Map(key), kind)
}

const fn entry(number: u32, name: &'static str, shape: Shape, kind: Kind) -> Entry {
    Entry {
        number,
        name,
        shape,
        kind,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Group {
    Preferences,
    Frecency,
}

impl Group {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "preferences" => Some(Self::Preferences),
            "frecency" => Some(Self::Frecency),
            _ => None,
        }
    }

    fn entries(self) -> &'static [Entry] {
        match self {
            Self::Preferences => schema::PREFERENCES,
            Self::Frecency => schema::FRECENCY,
        }
    }
}

pub fn read(group: Group, bytes: &[u8]) -> Option<Map<String, Value>> {
    read_message(bytes, group.entries())
}

pub fn data_version(bytes: &[u8]) -> Option<u64> {
    varint_at_path(bytes, &DATA_VERSION_PATH)
}

fn fields(bytes: &[u8]) -> Option<Vec<Field>> {
    let mut found = Vec::new();
    let mut position = 0;

    while position < bytes.len() {
        let field = read_field(bytes, position)?;
        position = field.end;
        found.push(field);
    }

    Some(found)
}

fn payload<'a>(bytes: &'a [u8], field: &Field) -> Option<&'a [u8]> {
    (field.wire == WIRE_TYPE_LENGTH_DELIMITED)
        .then(|| &bytes[field.payload_start..field.payload_end])
}

fn wire_of(kind: Kind) -> u8 {
    match kind {
        Kind::Flag | Kind::Integer | Kind::Id => WIRE_TYPE_VARINT,
        Kind::Fixed | Kind::Snowflake => WIRE_TYPE_FIXED64,
        Kind::Float => WIRE_TYPE_FIXED32,
        Kind::Text | Kind::Message(_) => WIRE_TYPE_LENGTH_DELIMITED,
    }
}

fn default_of(kind: Kind) -> Value {
    match kind {
        Kind::Flag => Value::Bool(false),
        Kind::Integer | Kind::Fixed => Value::from(0),
        Kind::Id | Kind::Snowflake => Value::from("0"),
        Kind::Float => Value::from(0.0),
        Kind::Text => Value::from(""),
        Kind::Message(_) => Value::Object(Map::new()),
    }
}

fn read_message(bytes: &[u8], entries: &'static [Entry]) -> Option<Map<String, Value>> {
    let mut message = Map::new();

    for field in fields(bytes)? {
        let Some(entry) = entries.iter().find(|entry| entry.number == field.number) else {
            continue;
        };

        read_entry(bytes, &field, entry, &mut message);
    }

    Some(message)
}

fn read_entry(bytes: &[u8], field: &Field, entry: &Entry, message: &mut Map<String, Value>) {
    let name = || entry.name.to_owned();

    match entry.shape {
        Shape::One => {
            if let Some(value) = read_value(bytes, field, entry.kind) {
                message.insert(name(), value);
            }
        }
        Shape::Wrapped => {
            if let Some(value) =
                payload(bytes, field).and_then(|inner| read_part(inner, WRAPPED_VALUE, entry.kind))
            {
                message.insert(name(), value);
            }
        }
        Shape::Many => {
            if let Some(mut values) = read_items(bytes, field, entry.kind)
                && let Value::Array(items) = message
                    .entry(name())
                    .or_insert_with(|| Value::Array(Vec::new()))
            {
                items.append(&mut values);
            }
        }
        Shape::Map(key) => {
            if let Some((key, value)) =
                payload(bytes, field).and_then(|inner| read_pair(inner, key, entry.kind))
                && let Value::Object(pairs) = message
                    .entry(name())
                    .or_insert_with(|| Value::Object(Map::new()))
            {
                pairs.insert(key, value);
            }
        }
    }
}

fn read_pair(bytes: &[u8], key: Kind, kind: Kind) -> Option<(String, Value)> {
    let Value::String(key) = read_part(bytes, MAP_KEY, key)? else {
        return None;
    };

    Some((key, read_part(bytes, MAP_VALUE, kind)?))
}

fn read_part(bytes: &[u8], number: u32, kind: Kind) -> Option<Value> {
    fields(bytes)?
        .iter()
        .rfind(|field| field.number == number)
        .map_or_else(
            || Some(default_of(kind)),
            |field| read_value(bytes, field, kind),
        )
}

fn read_items(bytes: &[u8], field: &Field, kind: Kind) -> Option<Vec<Value>> {
    if field.wire == wire_of(kind) {
        return read_value(bytes, field, kind).map(|value| vec![value]);
    }

    let mut packed = payload(bytes, field)?;
    let mut items = Vec::new();

    while !packed.is_empty() {
        let (value, size) = read_packed(packed, kind)?;
        items.push(value);
        packed = &packed[size..];
    }

    Some(items)
}

fn read_packed(bytes: &[u8], kind: Kind) -> Option<(Value, usize)> {
    match wire_of(kind) {
        WIRE_TYPE_VARINT => {
            let (value, size) = read_varint(bytes, 0)?;
            Some((number_value(kind, value), size))
        }
        WIRE_TYPE_FIXED64 => {
            let value = u64::from_le_bytes(*bytes.first_chunk()?);
            Some((number_value(kind, value), size_of::<u64>()))
        }
        WIRE_TYPE_FIXED32 => {
            let value = f32::from_le_bytes(*bytes.first_chunk()?);
            Some((float_value(value), size_of::<f32>()))
        }
        _ => None,
    }
}

fn read_value(bytes: &[u8], field: &Field, kind: Kind) -> Option<Value> {
    if field.wire != wire_of(kind) {
        return None;
    }

    match kind {
        Kind::Text => core::str::from_utf8(payload(bytes, field)?)
            .ok()
            .map(Value::from),
        Kind::Message(entries) => read_message(payload(bytes, field)?, entries).map(Value::Object),
        Kind::Float => {
            let start = field.end.checked_sub(size_of::<f32>())?;
            read_packed(&bytes[start..field.end], kind).map(|(value, _)| value)
        }
        Kind::Fixed | Kind::Snowflake => {
            let start = field.end.checked_sub(size_of::<u64>())?;
            read_packed(&bytes[start..field.end], kind).map(|(value, _)| value)
        }
        Kind::Flag | Kind::Integer | Kind::Id => Some(number_value(kind, field.value)),
    }
}

fn number_value(kind: Kind, value: u64) -> Value {
    match kind {
        Kind::Flag => Value::Bool(value != 0),
        Kind::Id | Kind::Snowflake => Value::String(value.to_string()),
        _ => Value::from(value.cast_signed()),
    }
}

fn float_value(value: f32) -> Value {
    Number::from_f64(f64::from(value)).map_or(Value::Null, Value::Number)
}
