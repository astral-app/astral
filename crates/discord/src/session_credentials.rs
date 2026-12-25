use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};

const IDENTIFY: i64 = 2;
const RESUME: i64 = 6;
const API_BASE: &str = "https://discord.com/api/v9";
const TIMEOUT_MS: u64 = 15_000;

#[derive(Clone, Default)]
struct Credentials {
    token: String,
    properties: Option<Value>,
}

static CURRENT: Mutex<Option<Credentials>> = Mutex::new(None);

fn current() -> MutexGuard<'static, Option<Credentials>> {
    CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn remember_from_frame(frame: &Value) {
    let op = frame.get("op").and_then(Value::as_i64);

    if !matches!(op, Some(IDENTIFY | RESUME)) {
        return;
    }

    let Some(token) = frame
        .pointer("/d/token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    else {
        return;
    };

    let mut credentials = current();
    let properties = frame
        .pointer("/d/properties")
        .filter(|properties| properties.is_object())
        .cloned()
        .or_else(|| {
            credentials
                .as_ref()
                .and_then(|known| known.properties.clone())
        });

    *credentials = Some(Credentials {
        token: token.to_owned(),
        properties,
    });
}

pub fn forget() {
    *current() = None;
}

pub fn known() -> bool {
    current().is_some()
}

/// The text with the login replaced, or `None` when it does not contain it.
pub fn without_login(text: &str, mask: &str) -> Option<String> {
    let current = current();
    let token = &current.as_ref()?.token;

    text.contains(token.as_str())
        .then(|| text.replace(token.as_str(), mask))
}

fn text<'a>(properties: Option<&'a Value>, field: &str) -> Option<&'a str> {
    properties?
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

pub fn request_options(method: &str, path: &str, body: &str) -> Option<Value> {
    let credentials = current().clone()?;
    let properties = credentials.properties.as_ref();
    let mut headers = json!({
        "authorization": credentials.token,
        "accept": "application/json",
    });

    if let Some(properties) = properties {
        headers["x-super-properties"] = json!(astral_base::base64::encode_base64(
            properties.to_string().as_bytes()
        ));
    }

    if let Some(agent) = text(properties, "browser_user_agent") {
        headers["user-agent"] = json!(agent);
    }

    if let Some(locale) = text(properties, "system_locale") {
        headers["x-discord-locale"] = json!(locale);
    }

    let mut options = json!({
        "url": format!("{API_BASE}{path}"),
        "method": method,
        "headers": headers,
        "timeout_ms": TIMEOUT_MS,
    });

    if !body.is_empty() {
        options["headers"]["content-type"] = json!("application/json");
        options["body"] = json!(body);
    }

    Some(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identify_then_resume_keeps_properties() {
        forget();
        remember_from_frame(&json!({"op": 1, "d": 5}));
        assert!(request_options("GET", "/users/@me", "").is_none());

        remember_from_frame(
            &json!({"op": 2, "d": {"token": "first", "properties": {"system_locale": "de", "browser_user_agent": "Discord/1"}}}),
        );
        remember_from_frame(
            &json!({"op": 6, "d": {"token": "second", "session_id": "s", "seq": 3}}),
        );

        let options = request_options("POST", "/oauth2/authorize", "{}").expect("options");
        assert_eq!(
            options["url"],
            "https://discord.com/api/v9/oauth2/authorize"
        );
        assert_eq!(options["headers"]["authorization"], "second");
        assert_eq!(options["headers"]["x-discord-locale"], "de");
        assert_eq!(options["headers"]["user-agent"], "Discord/1");
        assert_eq!(options["headers"]["content-type"], "application/json");
        assert_eq!(options["body"], "{}");
        forget();
    }
}
