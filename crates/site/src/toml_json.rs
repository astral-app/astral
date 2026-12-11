use serde_json::{Map, Value as Json, json};
use toml::Value;

fn convert(value: Value) -> Json {
    match value {
        Value::String(text) => Json::String(text),
        Value::Integer(number) => Json::from(number),
        Value::Float(number) => serde_json::Number::from_f64(number).map_or(Json::Null, Json::Number),
        Value::Boolean(flag) => Json::Bool(flag),
        Value::Datetime(datetime) => Json::String(datetime.to_string()),
        Value::Array(items) => Json::Array(items.into_iter().map(convert).collect()),
        Value::Table(table) => Json::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, convert(value)))
                .collect::<Map<String, Json>>(),
        ),
    }
}

pub fn parse(text: &str) -> String {
    match text.parse::<toml::Table>() {
        Ok(table) => json!({ "value": convert(Value::Table(table)) }),
        Err(error) => json!({ "error": error.message().to_owned() }),
    }
    .to_string()
}
