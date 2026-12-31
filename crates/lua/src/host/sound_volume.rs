use serde_json::Value;

const FULL: f64 = 1.0;

fn key(identifier: &str) -> String {
    format!("{identifier}.sound_volume")
}

/// How loud a plugin's sounds may be, from 0 to 1.
pub fn get(identifier: &str) -> f64 {
    super::stored_number(&key(identifier), FULL).clamp(0.0, FULL)
}

pub fn set(identifier: &str, volume: f64) {
    let volume = volume.clamp(0.0, FULL);

    let stored = if volume < FULL {
        Value::from(volume)
    } else {
        Value::Null
    };

    super::store(&key(identifier), stored);
}
