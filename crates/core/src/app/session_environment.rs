use serde_json::{Value, json};

use crate::plugins::trace::SessionVersions;

const UNKNOWN: &str = "unknown";
const VERSION_KEYS: [&str; 4] = ["astral", "discord", "phoenix", "engine"];
const BUILD_KEYS: [&str; 4] = ["commit", "package_version", "binary_uuid", "phoenix_uuid"];

/// The environment a report about something that happened at a time belongs to. Without a time it was the
/// session before this one. Versions nobody saved are unknown, never those running now.
pub fn at(
    time: Option<i64>,
    now_running: Value,
    session_started: i64,
    previous: Option<&SessionVersions>,
) -> Value {
    if time.is_some_and(|time| session_started > 0 && time > session_started) {
        return now_running;
    }

    previous
        .filter(|previous| time.is_none_or(|time| time >= previous.started))
        .and_then(saved)
        .unwrap_or_else(|| without_versions(now_running))
}

fn saved(session: &SessionVersions) -> Option<Value> {
    let mut environment: Value = serde_json::from_str(&session.environment).ok()?;
    environment
        .as_object_mut()?
        .insert("plugin_versions".to_owned(), json!(session.plugins));

    Some(environment)
}

fn without_versions(mut environment: Value) -> Value {
    let Some(fields) = environment.as_object_mut() else {
        return environment;
    };

    for key in VERSION_KEYS {
        fields.insert(key.to_owned(), json!(UNKNOWN));
    }

    for key in BUILD_KEYS {
        fields.remove(key);
    }

    fields.remove("plugins");
    fields.remove("plugin_versions");

    environment
}
