use serde_json::{Value, json};

use crate::settings::pages::{store_value, stored_value};

const SETTING: &str = "crash-held";

pub fn held(stored: Option<&Value>) -> Vec<String> {
    stored
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

pub fn with_hold(mut held: Vec<String>, identifier: &str) -> Vec<String> {
    if !held.iter().any(|entry| entry == identifier) {
        held.push(identifier.to_owned());
    }
    held
}

pub fn without_hold(held: Vec<String>, identifier: &str) -> Option<Vec<String>> {
    let before = held.len();
    let remaining: Vec<String> = held
        .into_iter()
        .filter(|entry| entry != identifier)
        .collect();
    (remaining.len() != before).then_some(remaining)
}

pub fn is_held(identifier: &str) -> bool {
    held(stored_value(SETTING).as_ref())
        .iter()
        .any(|entry| entry == identifier)
}

pub fn hold(identifier: &str) {
    let held = with_hold(held(stored_value(SETTING).as_ref()), identifier);
    store_value(SETTING, json!(held));
}

pub fn release(identifier: &str) -> bool {
    let Some(remaining) = without_hold(held(stored_value(SETTING).as_ref()), identifier) else {
        return false;
    };
    store_value(SETTING, json!(remaining));
    true
}
