use std::sync::OnceLock;

use serde_json::{Value, json};

/// Answers a request in place of the internet, or leaves it alone.
pub type StandIn = fn(&Value) -> Option<Value>;

static STAND_IN: OnceLock<StandIn> = OnceLock::new();

/// Lets a simulated phone answer for servers it made up itself.
pub fn stand_in_with(answer: StandIn) {
    let _ = STAND_IN.set(answer);
}

pub(crate) fn stand_in(options: &Value) -> Option<Value> {
    STAND_IN.get().and_then(|answer| answer(options))
}

pub const MAX_RESPONSE_BYTES: u64 = 1 << 20;
pub const DEFAULT_TIMEOUT_MS: u64 = 15_000;
pub const TOO_LARGE: &str = "response body exceeds 1 MiB";

pub fn failure(url: &str, error: &str) -> Value {
    json!({ "status": 0, "ok": false, "url": url, "headers": {}, "body": "", "error": error })
}

pub fn shaped(
    url: &str,
    status: u16,
    headers: &Value,
    body: Vec<u8>,
    too_large: bool,
    protocol: &str,
) -> Value {
    let mut result = json!({
        "status": status,
        "ok": (200..300).contains(&status) && !too_large,
        "url": url,
        "headers": headers,
        "protocol": protocol,
    });

    match String::from_utf8(body) {
        Ok(text) => result["body"] = json!(text),
        Err(error) => {
            result["body"] = json!("");
            result["body_base64"] = json!(astral_base::base64::encode_base64(error.as_bytes()));
        }
    }

    if too_large {
        result["error"] = json!(TOO_LARGE);
    }

    result
}

pub fn answer(url: &str, status: u16, headers: &Value, mut body: Vec<u8>, protocol: &str) -> Value {
    let limit = usize::try_from(MAX_RESPONSE_BYTES).unwrap_or(usize::MAX);
    let too_large = body.len() > limit;

    body.truncate(limit);
    shaped(url, status, headers, body, too_large, protocol)
}
