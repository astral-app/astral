use serde_json::{Map, Value, json};

const MAX_TITLE: usize = 200;
const MAX_DETAIL: usize = 16 * 1024;
const MAX_FIELD: usize = 256;
const KINDS: [&str; 3] = ["plugin", "crash", "hang"];
const PLATFORMS: [&str; 2] = ["ios", "android"];

pub fn clipped(value: Option<&Value>, limit: usize) -> String {
    let text = value.and_then(Value::as_str).unwrap_or_default();

    text.chars().take(limit).collect()
}

pub fn valid_fingerprint(fingerprint: &str) -> bool {
    fingerprint.len() == 16 && fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn environment(source: Option<&Value>) -> Value {
    let mut cleaned = Map::new();

    for (key, value) in source
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .take(40)
    {
        let cleaned_value = match value {
            Value::String(text) => json!(text.chars().take(MAX_FIELD).collect::<String>()),
            Value::Number(_) | Value::Bool(_) => value.clone(),
            Value::Array(items) => json!(
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .take(64)
                    .map(|item| item.chars().take(MAX_FIELD).collect::<String>())
                    .collect::<Vec<_>>()
            ),
            _ => continue,
        };

        cleaned.insert(key.chars().take(64).collect(), cleaned_value);
    }

    Value::Object(cleaned)
}

const PLACEHOLDER_DETAILS: [&str; 2] = ["crash", "no system diagnostic details were available."];

fn actionable(kind: &str, detail: &str) -> bool {
    let detail = detail.trim().to_ascii_lowercase();

    kind == "plugin"
        || !(detail.is_empty() || detail == kind || PLACEHOLDER_DETAILS.contains(&detail.as_str()))
}

/// What is kept of a report, or nothing when it can't be one.
pub fn cleaned_report(raw: &Value) -> Option<Value> {
    let kind = clipped(raw.get("kind"), 16);
    let fingerprint = clipped(raw.get("fingerprint"), 32);
    let title = clipped(raw.get("title"), MAX_TITLE);

    if !KINDS.contains(&kind.as_str()) || !valid_fingerprint(&fingerprint) || title.is_empty() {
        return None;
    }

    let environment = environment(raw.get("environment"));
    let platform = clipped(environment.get("platform"), 16);

    if !PLATFORMS.contains(&platform.as_str()) {
        return None;
    }

    let detail = clipped(raw.get("detail"), MAX_DETAIL);

    if !actionable(&kind, &detail) {
        return None;
    }

    Some(json!({
        "kind": kind,
        "fingerprint": fingerprint,
        "title": title,
        "detail": detail,
        "plugin": clipped(raw.get("plugin"), MAX_FIELD),
        "hook": clipped(raw.get("hook"), MAX_FIELD),
        "frame": clipped(raw.get("frame"), MAX_FIELD),
        "environment": environment,
    }))
}
