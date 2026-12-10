use js_sys::{JSON, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["browser", "storage", "local"], js_name = get)]
    fn storage_get(defaults: &JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = ["browser", "storage", "local"], js_name = set)]
    fn storage_set(values: &JsValue) -> Promise;
    #[wasm_bindgen(js_namespace = ["browser", "runtime"], js_name = sendNativeMessage)]
    pub fn send_native_message(message: &JsValue) -> Promise;
}

pub fn to_js(value: &serde_json::Value) -> Result<JsValue, JsValue> {
    JSON::parse(&value.to_string())
}

pub fn from_js(value: &JsValue) -> Option<serde_json::Value> {
    let text = JSON::stringify(value).ok()?.as_string()?;

    serde_json::from_str(&text).ok()
}

pub async fn settings() -> Result<serde_json::Value, JsValue> {
    let defaults = serde_json::to_value(crate::links::Settings::default())
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let stored = JsFuture::from(storage_get(&to_js(&defaults)?)).await?;
    let mut merged = defaults;

    if let (Some(merged), Some(serde_json::Value::Object(stored))) =
        (merged.as_object_mut(), from_js(&stored))
    {
        merged.extend(stored);
    }

    Ok(merged)
}

pub async fn save(values: &serde_json::Value) -> Result<(), JsValue> {
    JsFuture::from(storage_set(&to_js(values)?)).await?;

    Ok(())
}
