use serde_json::{Value, json};
use worker::js_sys::{Array, Function, JSON, Promise, Reflect, Uint8Array, global};
use worker::wasm_bindgen::{JsCast, JsValue};
use worker::wasm_bindgen_futures::JsFuture;
use worker::{Error, Result};

const NAME: &str = "RSASSA-PKCS1-v1_5";

pub fn object(value: &Value) -> Result<JsValue> {
    JSON::parse(&value.to_string()).map_err(Error::from)
}

pub fn bytes(value: &[u8]) -> JsValue {
    Uint8Array::from(value).into()
}

/// The algorithm GitHub signs its tokens with, and expects an app's to be signed with.
pub fn algorithm() -> Result<JsValue> {
    object(&json!({ "name": NAME, "hash": "SHA-256" }))
}

/// Calls a function of the runtime's own cryptography and waits for its answer.
pub async fn subtle(name: &str, arguments: &[JsValue]) -> Result<JsValue> {
    let crypto = Reflect::get(&global(), &"crypto".into())?;
    let subtle = Reflect::get(&crypto, &"subtle".into())?;
    let method: Function = Reflect::get(&subtle, &name.into())?.dyn_into()?;
    let promise: Promise = method
        .apply(&subtle, &arguments.iter().collect::<Array>())?
        .dyn_into()?;

    JsFuture::from(promise).await.map_err(Error::from)
}

pub async fn signed(key: &[u8], message: &[u8]) -> Result<Vec<u8>> {
    let uses = Array::of1(&"sign".into());
    let imported = subtle(
        "importKey",
        &[
            "pkcs8".into(),
            bytes(key),
            algorithm()?,
            false.into(),
            uses.into(),
        ],
    )
    .await?;
    let signature = subtle("sign", &[algorithm()?, imported, bytes(message)]).await?;

    Ok(Uint8Array::new(&signature).to_vec())
}
