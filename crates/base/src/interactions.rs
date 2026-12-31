use std::collections::BTreeMap;

use serde_json::{Value, json};

pub const COMMAND: u64 = 2;
pub const CONTROL: u64 = 3;
pub const FORM: u64 = 5;
pub const ROW: u64 = 1;
pub const TEXT_MENU: u64 = 3;
pub const PERSON_MENU: u64 = 5;
pub const ROLE_MENU: u64 = 6;
pub const MENTION_MENU: u64 = 7;
pub const CHANNEL_MENU: u64 = 8;
pub const EPHEMERAL: u64 = 1 << 6;
pub const BUILT: u64 = 1 << 15;
pub const NO_ANSWER: u64 = 1;

const MENUS: [u64; 5] = [
    TEXT_MENU,
    PERSON_MENU,
    ROLE_MENU,
    MENTION_MENU,
    CHANNEL_MENU,
];

const HELD: [&str; 2] = ["accessory", "component"];

/// Whether a message is laid out by its parts instead of holding text with controls below.
pub fn is_built(components: &[Value]) -> bool {
    components.iter().any(|part| part["type"] != ROW)
}

/// Calls `visit` with every part of a message or form, the outer ones first.
pub fn each_part(parts: &mut [Value], visit: &mut impl FnMut(&mut Value)) {
    for part in parts {
        visit(part);

        if let Some(held) = part.get_mut("components").and_then(Value::as_array_mut) {
            each_part(held, visit);
        }

        for name in HELD {
            if let Some(held) = part.get_mut(name) {
                each_part(core::slice::from_mut(held), visit);
            }
        }
    }
}

/// Fills in what Discord's servers add to parts before a client sees them.
pub fn complete(components: &mut [Value]) {
    let mut number = 0;

    each_part(components, &mut |part| {
        let Some(fields) = part.as_object_mut() else {
            return;
        };

        let Some(kind) = fields.get("type").and_then(Value::as_u64) else {
            return;
        };

        number += 1;
        fields.entry("id").or_insert_with(|| json!(number));

        if MENUS.contains(&kind) {
            fields.entry("min_values").or_insert_with(|| json!(1));
            fields.entry("max_values").or_insert_with(|| json!(1));
        }
    });
}

/// What someone entered in a sent form, by the name of each field.
pub fn form_fields(components: &Value) -> BTreeMap<String, Value> {
    let mut parts = components.as_array().cloned().unwrap_or_default();
    let mut fields = BTreeMap::new();

    each_part(&mut parts, &mut |part| {
        let answer = part.get("values").or_else(|| part.get("value"));

        if let (Some(name), Some(answer)) = (part["custom_id"].as_str(), answer) {
            fields.insert(name.to_owned(), answer.clone());
        }
    });

    fields
}
