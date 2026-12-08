use serde_json::Value;

use crate::syntax::tree::Statement;

fn strip_spans(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("span");
            map.values_mut().for_each(strip_spans);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_spans),
        _ => {}
    }
}

pub fn origin(statement: &Statement) -> String {
    let mut value = serde_json::to_value(statement).unwrap_or(Value::Null);
    strip_spans(&mut value);
    value.to_string()
}
