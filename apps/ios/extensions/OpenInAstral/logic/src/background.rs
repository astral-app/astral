use js_sys::Promise;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

use crate::browser;

const SETTINGS_OPERATIONS: [&str; 2] = ["links", "page"];

async fn answer(mut request: Value) -> Result<JsValue, JsValue> {
    let operation = request["op"].as_str().unwrap_or_default().to_owned();

    if SETTINGS_OPERATIONS.contains(&operation.as_str()) {
        request["settings"] = browser::settings().await?;
    }

    let reply: Value = serde_json::from_str(&crate::request::handle(&request.to_string()))
        .map_err(|error| JsValue::from_str(&error.to_string()))?;

    if let Some(error) = reply.get("error").and_then(Value::as_str) {
        return Err(js_sys::Error::new(&format!("Failed to answer {operation}: {error}")).into());
    }

    browser::to_js(&reply["ok"])
}

async fn forward_stage(stage: String) -> Result<JsValue, JsValue> {
    let message = browser::to_js(&json!({ "browserLoginStage": stage }))?;
    let _ = JsFuture::from(browser::send_native_message(&message)).await;

    Ok(JsValue::UNDEFINED)
}

#[wasm_bindgen]
pub fn on_message(message: JsValue) -> Promise {
    let parsed = browser::from_js(&message).unwrap_or(Value::Null);

    if let Some(request) = parsed.get("logic").filter(|request| request.is_object()) {
        return future_to_promise(answer(request.clone()));
    }

    if let Some(stage) = parsed.get("browserLoginStage").and_then(Value::as_str) {
        return future_to_promise(forward_stage(stage.to_owned()));
    }

    Promise::resolve(&JsValue::UNDEFINED)
}
