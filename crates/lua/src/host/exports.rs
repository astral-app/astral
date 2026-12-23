use core::ffi::{c_char, c_int};

use serde_json::{Value, json};

use crate::host::events;
use crate::host::http::{self as http, HttpRequest, HttpResponse};
use crate::host::install::{decode_base64, encode_base64};
use crate::host::nodes;
use crate::host::ui;
use crate::host::{self as host, Config, PlatformCall};
use crate::support::bridge::{AstralRustString, bytes, optional, text};
use crate::support::settings_store::AstralSettingsHandle;

fn json_text(value: &Value) -> AstralRustString {
    AstralRustString::new(value.to_string().into_bytes())
}

fn parsed(data: *const c_char, length: usize) -> Value {
    serde_json::from_slice(bytes(data, length)).unwrap_or(Value::Null)
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn present(data: *const c_char, length: usize, flag: c_int) -> Option<Vec<u8>> {
    (flag != 0).then(|| bytes(data, length).to_vec())
}

fn headers_from(value: &Value) -> Vec<(String, String)> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pair| {
            Some((
                pair.get(0)?.as_str()?.to_owned(),
                pair.get(1)?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

fn headers_json(headers: &[(String, String)]) -> Value {
    Value::Array(
        headers
            .iter()
            .map(|(name, value)| json!([name, value]))
            .collect(),
    )
}

fn request_from(value: &Value) -> HttpRequest {
    HttpRequest {
        method: value
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        url: value
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        path: value
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        headers: headers_from(value.get("headers").unwrap_or(&Value::Null)),
        body: value
            .get("body_base64")
            .and_then(Value::as_str)
            .and_then(decode_base64)
            .unwrap_or_default(),
    }
}

fn request_json(request: &HttpRequest) -> Value {
    json!({
        "method": request.method, "url": request.url, "path": request.path,
        "headers": headers_json(&request.headers), "body_base64": encode_base64(&request.body),
    })
}

fn response_from(value: &Value) -> HttpResponse {
    HttpResponse {
        status: value.get("status").and_then(Value::as_i64).unwrap_or(200),
        headers: headers_from(value.get("headers").unwrap_or(&Value::Null)),
        body: value
            .get("body_base64")
            .and_then(Value::as_str)
            .and_then(decode_base64)
            .unwrap_or_default(),
    }
}

fn response_json(response: &HttpResponse) -> Value {
    json!({"status": response.status, "headers": headers_json(&response.headers), "body_base64": encode_base64(&response.body)})
}
