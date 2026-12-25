use serde_json::{Map, Number, Value};

fn to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => Value::Number(number.into()),
        toml::Value::Float(number) => Number::from_f64(number).map_or(Value::Null, Value::Number),
        toml::Value::Boolean(flag) => Value::Bool(flag),
        toml::Value::Datetime(moment) => Value::String(moment.to_string()),
        toml::Value::Array(items) => Value::Array(items.into_iter().map(to_json).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, to_json(value)))
                .collect(),
        ),
    }
}

pub fn parse(text: &str) -> Result<Value, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|error: toml::de::Error| error.to_string().trim().to_owned())?;

    Ok(to_json(toml::Value::Table(table)))
}

fn bare_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// Text of several lines as TOML's literal block, when it holds nothing such a block cannot.
fn many_lines(text: &str) -> Option<String> {
    let plain = text
        .chars()
        .all(|letter| matches!(letter, '\n' | '\t') || !letter.is_control());

    (text.contains('\n') && plain && !text.contains("'''") && !text.ends_with('\''))
        .then(|| format!("'''\n{text}'''"))
}

fn format_key(key: &str) -> String {
    if bare_key(key) {
        key.to_owned()
    } else {
        quoted(key)
    }
}

fn format_number(number: &Number) -> String {
    if number.is_i64() || number.is_u64() {
        return number.to_string();
    }

    let value = number.as_f64().unwrap_or_default();
    let rounded = (value * 1000.0).round() / 1000.0;

    format!("{rounded}")
}

fn format_value(value: &Value) -> String {
    match value {
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(format_value)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::String(text) => quoted(text),
        Value::Number(number) => format_number(number),
        Value::Bool(flag) => flag.to_string(),
        Value::Object(table) => format!(
            "{{ {} }}",
            table
                .iter()
                .filter(|(_, value)| !value.is_null())
                .map(|(key, value)| format!("{} = {}", format_key(key), format_value(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Null => String::new(),
    }
}

fn is_table_array(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|items| !items.is_empty() && items.iter().all(Value::is_object))
}

fn header(path: &[&str]) -> String {
    path.iter()
        .map(|key| format_key(key))
        .collect::<Vec<_>>()
        .join(".")
}

fn write_table(lines: &mut Vec<String>, table: &Map<String, Value>, path: &[&str]) {
    let scalars: Vec<(&String, &Value)> = table
        .iter()
        .filter(|(_, value)| !value.is_null() && !value.is_object() && !is_table_array(value))
        .collect();

    if !path.is_empty() && !scalars.is_empty() {
        lines.push(String::new());
        lines.push(format!("[{}]", header(path)));
    }

    for (key, value) in scalars {
        let shown = value
            .as_str()
            .and_then(many_lines)
            .unwrap_or_else(|| format_value(value));
        lines.push(format!("{} = {shown}", format_key(key)));
    }

    for (key, value) in table {
        if let Value::Object(child) = value {
            let nested: Vec<&str> = path.iter().copied().chain([key.as_str()]).collect();
            write_table(lines, child, &nested);
        }
    }

    for (key, value) in table {
        let Some(entries) = value.as_array().filter(|_| is_table_array(value)) else {
            continue;
        };

        let nested: Vec<&str> = path.iter().copied().chain([key.as_str()]).collect();

        for entry in entries.iter().filter_map(Value::as_object) {
            lines.push(String::new());
            lines.push(format!("[[{}]]", header(&nested)));

            for (field, item) in entry.iter().filter(|(_, item)| !item.is_null()) {
                lines.push(format!("{} = {}", format_key(field), format_value(item)));
            }
        }
    }
}

pub fn stringify(value: &Value) -> String {
    let mut lines = Vec::new();

    if let Value::Object(table) = value {
        write_table(&mut lines, table, &[]);
    }

    format!("{}\n", lines.join("\n").trim_start_matches('\n'))
}
