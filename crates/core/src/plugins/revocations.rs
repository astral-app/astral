use serde_json::Value;

pub fn entries(catalog: &Value) -> Value {
    Value::Array(
        catalog
            .get("revoked")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|entry| {
                entry.get("id").is_some_and(Value::is_string)
                    && entry.get("versions").is_some_and(Value::is_array)
            })
            .cloned()
            .collect(),
    )
}

pub fn reason(catalog: &Value, identifier: &str, version: &str) -> Option<String> {
    catalog
        .get("revoked")?
        .as_array()?
        .iter()
        .find(|entry| lists(entry, identifier, version))
        .map(|entry| {
            entry
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        })
}

fn lists(entry: &Value, identifier: &str, version: &str) -> bool {
    entry.get("id").and_then(Value::as_str) == Some(identifier)
        && entry
            .get("versions")
            .and_then(Value::as_array)
            .is_some_and(|versions| {
                versions
                    .iter()
                    .any(|listed| listed.as_str() == Some(version))
            })
}
