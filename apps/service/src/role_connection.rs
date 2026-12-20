use serde_json::{Value, json};

use crate::roles::Standing;

pub fn metadata(found: Standing) -> Value {
    json!({
        "addon_developer": u8::from(found.contribution.addon_developer()),
        "contributor": u8::from(found.contribution.contributor()),
        "sponsor": u8::from(found.sponsor),
        "answers": found.answers,
        "hours": found.hours,
    })
}

fn number(value: &Value) -> Option<u64> {
    match value {
        Value::String(text) => text.parse().ok(),
        Value::Bool(on) => Some(u64::from(*on)),
        other => other.as_u64(),
    }
}

pub fn matches(stored: &Value, wanted: &Value) -> bool {
    wanted.as_object().is_some_and(|wanted| {
        wanted
            .iter()
            .all(|(name, value)| number(&stored["metadata"][name]) == number(value))
    })
}

pub fn registered(held: &Value, wanted: &Value) -> bool {
    let (Some(held), Some(wanted)) = (held.as_array(), wanted.as_array()) else {
        return false;
    };

    held.len() == wanted.len()
        && wanted.iter().all(|record| {
            held.iter().any(|known| {
                record
                    .as_object()
                    .is_some_and(|fields| fields.iter().all(|(name, value)| &known[name] == value))
            })
        })
}
