use serde_json::{Map, Value};

const INDENT: &str = "\t";
const RESERVED: [&str; 24] = [
    "and", "break", "do", "else", "elseif", "end", "false", "fn", "for", "function", "global",
    "goto", "if", "in", "local", "nil", "not", "or", "repeat", "return", "switch", "then", "true",
    "until",
];

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");

    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other if other.is_control() => out.push_str(&format!("\\{}", other as u32)),
            other => out.push(other),
        }
    }

    out.push('"');
    out
}

fn key(name: &str) -> String {
    let identifier = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
        && !RESERVED.contains(&name);

    if identifier {
        name.to_owned()
    } else {
        format!("[{}]", quoted(name))
    }
}

fn table(entries: Vec<(Option<String>, String)>, depth: usize) -> String {
    if entries.is_empty() {
        return "{}".into();
    }

    let inner = INDENT.repeat(depth + 1);
    let mut out = String::from("{\n");

    for (name, value) in entries {
        match name {
            Some(name) => out.push_str(&format!("{inner}{name} = {value},\n")),
            None => out.push_str(&format!("{inner}{value},\n")),
        }
    }

    out.push_str(&INDENT.repeat(depth));
    out.push('}');
    out
}

fn object(fields: &Map<String, Value>, depth: usize) -> String {
    let mut sorted: Vec<(&String, &Value)> = fields
        .iter()
        .filter(|(_, value)| !value.is_null())
        .collect();
    sorted.sort_by(|left, right| left.0.cmp(right.0));

    table(
        sorted
            .into_iter()
            .map(|(name, value)| (Some(key(name)), literal(value, depth + 1)))
            .collect(),
        depth,
    )
}

pub fn literal(value: &Value, depth: usize) -> String {
    match value {
        Value::Null => "nil".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => quoted(text),
        Value::Array(items) => table(
            items
                .iter()
                .map(|item| (None, literal(item, depth + 1)))
                .collect(),
            depth,
        ),
        Value::Object(fields) => object(fields, depth),
    }
}

pub fn lua(kind: &str, props: &Map<String, Value>) -> String {
    table(
        vec![
            (Some("type".into()), quoted("native")),
            (Some("kind".into()), quoted(kind)),
            (Some("props".into()), object(props, 1)),
        ],
        0,
    )
}
