use serde_json::{Map, Value};

use super::{
    Entry, Group, Kind, MAP_KEY, MAP_VALUE, Shape, WRAPPED_VALUE, fields, payload, read_items,
    read_message, read_pair, wire_of,
};

use crate::protobuf::{Field, WIRE_TYPE_LENGTH_DELIMITED, write_message, write_varint};

const MALFORMED: &str = "Discord sent settings that can't be read";
const VERSIONS: &str = "versions";

pub fn changes(group: Group, bytes: &[u8], after: &Value) -> Result<Vec<u8>, String> {
    let entries = group.entries();
    let before = read_message(bytes, entries).ok_or(MALFORMED)?;
    let after = object(after, "settings")?;
    refuse_unknown(entries, after, "")?;

    let mut output = Vec::new();

    for entry in entries {
        if entry.name == VERSIONS || same(&before, after, entry.name) {
            continue;
        }

        let earlier = occurrences(bytes, entry.number)?;

        match present(after, entry.name) {
            Some(value) => write_entry(&mut output, bytes, &earlier, entry, value, entry.name)?,
            None => write_message(&mut output, entry.number, &[]),
        }
    }

    Ok(output)
}

fn present<'a>(message: &'a Map<String, Value>, name: &str) -> Option<&'a Value> {
    message.get(name).filter(|value| !value.is_null())
}

fn same(before: &Map<String, Value>, after: &Map<String, Value>, name: &str) -> bool {
    present(before, name) == present(after, name)
}

fn object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{path} must be a table"))
}

fn refuse_unknown(
    entries: &[Entry],
    message: &Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    match message
        .keys()
        .find(|name| !entries.iter().any(|entry| entry.name == name.as_str()))
    {
        Some(name) => Err(format!("Discord has no setting {}", below(path, name))),
        None => Ok(()),
    }
}

fn below(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}.{name}")
    }
}

fn occurrences(bytes: &[u8], number: u32) -> Result<Vec<Field>, String> {
    let mut found = fields(bytes).ok_or(MALFORMED)?;
    found.retain(|field| field.number == number);

    Ok(found)
}

fn write_changed(
    bytes: &[u8],
    entries: &'static [Entry],
    after: &Map<String, Value>,
    path: &str,
) -> Result<Vec<u8>, String> {
    refuse_unknown(entries, after, path)?;

    let before = read_message(bytes, entries).ok_or(MALFORMED)?;
    let changed: Vec<&Entry> = entries
        .iter()
        .filter(|entry| !same(&before, after, entry.name))
        .collect();

    let mut output = Vec::with_capacity(bytes.len());

    for field in fields(bytes).ok_or(MALFORMED)? {
        if !changed.iter().any(|entry| entry.number == field.number) {
            output.extend_from_slice(&bytes[field.start..field.end]);
        }
    }

    for entry in changed {
        if let Some(value) = present(after, entry.name) {
            let earlier = occurrences(bytes, entry.number)?;
            write_entry(
                &mut output,
                bytes,
                &earlier,
                entry,
                value,
                &below(path, entry.name),
            )?;
        }
    }

    Ok(output)
}

fn write_entry(
    output: &mut Vec<u8>,
    bytes: &[u8],
    earlier: &[Field],
    entry: &Entry,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    match entry.shape {
        Shape::One => {
            let inner = earlier.last().and_then(|field| payload(bytes, field));
            write_value(output, entry.number, entry.kind, value, inner, path)
        }
        Shape::Wrapped => {
            let mut inner = Vec::new();
            write_value(&mut inner, WRAPPED_VALUE, entry.kind, value, None, path)?;
            write_message(output, entry.number, &inner);

            Ok(())
        }
        Shape::Many => write_items(output, bytes, earlier, entry, value, path),
        Shape::Map(key) => write_pairs(output, bytes, earlier, entry, key, value, path),
    }
}

fn write_items(
    output: &mut Vec<u8>,
    bytes: &[u8],
    earlier: &[Field],
    entry: &Entry,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    let items = match value {
        Value::Array(items) => items.as_slice(),
        Value::Object(pairs) if pairs.is_empty() => &[],
        _ => return Err(format!("{path} must be a list")),
    };

    if wire_of(entry.kind) != WIRE_TYPE_LENGTH_DELIMITED {
        let mut packed = Vec::new();

        for item in items {
            write_scalar(&mut packed, entry.kind, item, path)?;
        }

        write_message(output, entry.number, &packed);
        return Ok(());
    }

    let known: Vec<(Value, &[u8])> = earlier
        .iter()
        .filter_map(|field| {
            let item = read_items(bytes, field, entry.kind)?.pop()?;
            Some((item, payload(bytes, field)?))
        })
        .collect();

    for (position, item) in items.iter().enumerate() {
        let inner = earlier_item(&known, item, position, items.len());
        write_value(output, entry.number, entry.kind, item, inner, path)?;
    }

    Ok(())
}

fn earlier_item<'a>(
    known: &[(Value, &'a [u8])],
    item: &Value,
    position: usize,
    count: usize,
) -> Option<&'a [u8]> {
    let id = item.get("id");

    known
        .iter()
        .find(|(before, _)| before == item)
        .or_else(|| {
            known
                .iter()
                .find(|(before, _)| id.is_some() && before.get("id") == id)
        })
        .or_else(|| {
            known
                .get(position)
                .filter(|(before, _)| count == known.len() && before.get("id") == id)
        })
        .map(|(_, raw)| *raw)
}

fn write_pairs(
    output: &mut Vec<u8>,
    bytes: &[u8],
    earlier: &[Field],
    entry: &Entry,
    key_kind: Kind,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    let no_pairs = Map::new();

    let pairs = match value {
        Value::Array(items) if items.is_empty() => &no_pairs,
        _ => object(value, path)?,
    };

    let mut known = Map::new();

    for (position, field) in earlier.iter().enumerate() {
        if let Some((key, _)) =
            payload(bytes, field).and_then(|inner| read_pair(inner, key_kind, entry.kind))
        {
            known.insert(key, Value::from(position));
        }
    }

    for (key, item) in pairs {
        let inner = known
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|position| payload(bytes, &earlier[position as usize]))
            .and_then(map_value);

        let path = below(path, key);
        let mut pair = Vec::new();
        write_value(
            &mut pair,
            MAP_KEY,
            key_kind,
            &Value::from(key.as_str()),
            None,
            &path,
        )?;
        write_value(&mut pair, MAP_VALUE, entry.kind, item, inner, &path)?;
        write_message(output, entry.number, &pair);
    }

    Ok(())
}

fn map_value(pair: &[u8]) -> Option<&[u8]> {
    let value = fields(pair)?
        .into_iter()
        .rfind(|field| field.number == MAP_VALUE)?;

    payload(pair, &value)
}

fn write_value(
    output: &mut Vec<u8>,
    number: u32,
    kind: Kind,
    value: &Value,
    earlier: Option<&[u8]>,
    path: &str,
) -> Result<(), String> {
    match kind {
        Kind::Text => {
            let text = value
                .as_str()
                .ok_or_else(|| format!("{path} must be text"))?;
            write_message(output, number, text.as_bytes());
        }
        Kind::Message(entries) => {
            let no_fields = Map::new();

            let message = match value {
                Value::Array(items) if items.is_empty() => &no_fields,
                _ => object(value, path)?,
            };

            let inner = write_changed(earlier.unwrap_or_default(), entries, message, path)?;
            write_message(output, number, &inner);
        }
        _ => {
            write_varint(output, (u64::from(number) << 3) | u64::from(wire_of(kind)));
            write_scalar(output, kind, value, path)?;
        }
    }

    Ok(())
}

fn write_scalar(output: &mut Vec<u8>, kind: Kind, value: &Value, path: &str) -> Result<(), String> {
    match kind {
        Kind::Flag => {
            let flag = value
                .as_bool()
                .ok_or_else(|| format!("{path} must be true or false"))?;
            write_varint(output, u64::from(flag));
        }
        Kind::Integer => write_varint(output, whole(value, path)?.cast_unsigned()),
        Kind::Fixed => output.extend_from_slice(&whole(value, path)?.to_le_bytes()),
        Kind::Id => write_varint(output, snowflake(value, path)?),
        Kind::Snowflake => output.extend_from_slice(&snowflake(value, path)?.to_le_bytes()),
        Kind::Float => {
            let number = value
                .as_f64()
                .ok_or_else(|| format!("{path} must be a number"))?;
            output.extend_from_slice(&(number as f32).to_le_bytes());
        }
        Kind::Text | Kind::Message(_) => return Err(format!("{path} can't be packed")),
    }

    Ok(())
}

fn whole(value: &Value, path: &str) -> Result<i64, String> {
    value
        .as_i64()
        .or_else(|| {
            value
                .as_f64()
                .filter(|number| number.fract() == 0.0 && number.abs() < i64::MAX as f64)
                .map(|number| number as i64)
        })
        .ok_or_else(|| format!("{path} must be a whole number"))
}

fn snowflake(value: &Value, path: &str) -> Result<u64, String> {
    value
        .as_str()
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| format!("{path} must be an ID as text"))
}
