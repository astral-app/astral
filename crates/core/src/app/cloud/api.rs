use serde_json::{Value, json};

pub const ORIGIN: &str = "https://api.astral.llc";
const TIMEOUT_MS: u64 = 20_000;
const UNAUTHORIZED: i64 = 401;
const DELETED: &str = "sync_deleted";

#[derive(Debug, PartialEq)]
pub struct ApiError {
    pub status: i64,
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn local(message: &str) -> ApiError {
        ApiError {
            status: 0,
            code: "client".into(),
            message: message.to_owned(),
        }
    }

    pub fn is_conflict(&self) -> bool {
        self.code == "sync_conflict"
    }

    pub fn deleted_elsewhere() -> ApiError {
        ApiError {
            code: DELETED.into(),
            ..ApiError::local("the cloud data was deleted on another device")
        }
    }

    pub fn is_deleted_elsewhere(&self) -> bool {
        self.code == DELETED
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub fn read_response(response: &Value) -> Result<Value, ApiError> {
    let status = response.get("status").and_then(Value::as_i64).unwrap_or(0);
    let body = response
        .get("body")
        .and_then(Value::as_str)
        .and_then(|body| serde_json::from_str::<Value>(body).ok())
        .unwrap_or(Value::Null);

    if response.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(body);
    }

    let message = match text(&body, "message") {
        message if !message.is_empty() => message,
        _ => match text(response, "error") {
            error if !error.is_empty() => error,
            _ => format!("the astral cloud answered {status}"),
        },
    };

    Err(ApiError {
        status,
        code: text(&body, "code"),
        message,
    })
}

pub fn call(
    method: &str,
    path: &str,
    body: Option<&Value>,
    token: Option<&str>,
) -> Result<Value, ApiError> {
    let mut headers = json!({"accept": "application/json"});

    if let Some(token) = token {
        headers["authorization"] = json!(format!("Bearer {token}"));
    }

    let mut options = json!({"url": format!("{ORIGIN}{path}"), "method": method, "headers": headers, "timeout_ms": TIMEOUT_MS});

    if let Some(body) = body {
        options["headers"]["content-type"] = json!("application/json");
        options["body"] = json!(body.to_string());
    }

    read_response(&crate::network::http::perform(&options))
}

pub fn authenticated(method: &str, path: &str, body: Option<&Value>) -> Result<Value, ApiError> {
    let Some(token) = super::account::token() else {
        return Err(ApiError::local("signed out"));
    };

    let result = call(method, path, body, Some(&token));

    if matches!(&result, Err(error) if error.status == UNAUTHORIZED) {
        super::account::expire();
    }

    result
}
