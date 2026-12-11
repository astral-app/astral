use serde_json::Value;

use crate::app::state::app;

pub fn get(bucket: &str, key: &str) -> Option<Value> {
    app()?.settings()?.get(bucket, key)
}

pub fn text(bucket: &str, key: &str) -> String {
    get(bucket, key)
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub fn flag(bucket: &str, key: &str) -> bool {
    get(bucket, key)
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

pub fn number(bucket: &str, key: &str) -> u64 {
    get(bucket, key)
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
}

pub fn put(bucket: &str, key: &str, value: Option<Value>) {
    let Some(mut settings) = app().and_then(|current| current.settings()) else {
        return;
    };

    match value {
        Some(value) => {
            settings.set(bucket, key, value);
        }
        None => settings.remove(bucket, key),
    }

    settings.save();
}

pub fn snapshot() -> Value {
    app()
        .and_then(|current| current.settings())
        .map_or(Value::Null, |mut settings| settings.snapshot())
}
