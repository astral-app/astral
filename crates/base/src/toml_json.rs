fn json(value: toml::Value) -> serde_json::Value {
    match value {
        toml::Value::String(text) => serde_json::Value::String(text),
        toml::Value::Integer(integer) => serde_json::Value::from(integer),
        toml::Value::Float(number) => serde_json::Number::from_f64(number)
            .map_or(serde_json::Value::Null, serde_json::Value::Number),
        toml::Value::Boolean(flag) => serde_json::Value::Bool(flag),
        toml::Value::Datetime(_) => serde_json::Value::Null,
        toml::Value::Array(entries) => {
            serde_json::Value::Array(entries.into_iter().map(json).collect())
        }
        toml::Value::Table(table) => serde_json::Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, json(value)))
                .collect(),
        ),
    }
}

pub fn without_nulls(value: &serde_json::Value) -> Option<serde_json::Value> {
    match value {
        serde_json::Value::Null => None,
        serde_json::Value::Array(items) => Some(serde_json::Value::Array(
            items.iter().filter_map(without_nulls).collect(),
        )),
        serde_json::Value::Object(members) => {
            Some(serde_json::Value::Object(members_without_nulls(members)))
        }
        other => Some(other.clone()),
    }
}

pub fn members_without_nulls(
    members: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    members
        .iter()
        .filter_map(|(key, member)| without_nulls(member).map(|kept| (key.clone(), kept)))
        .collect()
}

pub fn parse(text: &str) -> Option<serde_json::Value> {
    text.parse::<toml::Table>()
        .ok()
        .map(|table| json(toml::Value::Table(table)))
}
