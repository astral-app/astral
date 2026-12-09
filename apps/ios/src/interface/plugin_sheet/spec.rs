use objc2_core_foundation::CGFloat;
use objc2_foundation::NSRange;
use serde_json::{Map, Value};

pub(super) fn number(item: &Value, key: &str, fallback: CGFloat) -> CGFloat {
    item[key].as_f64().unwrap_or(fallback)
}

pub(super) fn text_value(item: &Value, key: &str) -> String {
    match &item[key] {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => if *flag { "1" } else { "0" }.to_owned(),
        _ => String::new(),
    }
}

pub(super) fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => text.trim_start().starts_with([
            'y', 'Y', 't', 'T', '1', '2', '3', '4', '5', '6', '7', '8', '9',
        ]),
        _ => false,
    }
}

pub(super) fn spec_flag(spec: &Value, key: &str, fallback: bool) -> bool {
    match &spec[key] {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        _ => fallback,
    }
}

pub(super) fn has(item: &Value, key: &str) -> bool {
    item.get(key).is_some_and(|value| !value.is_null())
}

pub(super) fn shape_of(value: &Value) -> Value {
    match value {
        Value::Array(children) => children.iter().map(shape_of).collect(),
        Value::Object(object) => {
            let kind = object
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let label = kind == "text" || kind == "heading";
            object
                .iter()
                .filter(|(key, _)| !(label && (*key == "text" || *key == "color")))
                .filter(|(key, _)| !(kind == "input" && *key == "value"))
                .map(|(key, child)| (key.clone(), shape_of(child)))
                .collect::<Map<String, Value>>()
                .into()
        }
        other => other.clone(),
    }
}

pub(super) fn item_list(value: &Value) -> Vec<Value> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item.is_object())
        .cloned()
        .collect()
}

pub(super) fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub(super) fn run_range(run: &Value) -> Option<NSRange> {
    let from = usize::try_from(run["from"].as_u64()?).ok()?;
    let to = usize::try_from(run["to"].as_u64()?).ok()?;

    (to > from).then(|| NSRange::new(from, to - from))
}
