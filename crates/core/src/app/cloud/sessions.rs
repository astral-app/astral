use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde_json::Value;

use super::api::{self, ApiError};

const PATH: &str = "/v1/account/sessions";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Session {
    pub id: String,
    #[serde(default)]
    pub device: Option<String>,
    pub used_at: i64,
    #[serde(default)]
    pub current: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Sessions {
    #[default]
    Unknown,
    Loading,
    Failed(String),
    Listed(Vec<Session>),
}

#[derive(Deserialize)]
struct Answer {
    sessions: Vec<Session>,
}

static SESSIONS: Mutex<Sessions> = Mutex::new(Sessions::Unknown);

fn held() -> MutexGuard<'static, Sessions> {
    SESSIONS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn current() -> Sessions {
    held().clone()
}

pub fn forget() {
    *held() = Sessions::Unknown;
}

pub fn read(answer: Result<Value, ApiError>) -> Sessions {
    let listed = answer.and_then(|answer| {
        serde_json::from_value::<Answer>(answer)
            .map_err(|_| ApiError::local("the astral cloud sent an unreadable device list"))
    });

    match listed {
        Ok(answer) => Sessions::Listed(answer.sessions),
        Err(error) => Sessions::Failed(error.message),
    }
}

fn request(method: &'static str, path: String) {
    *held() = Sessions::Loading;
    crate::support::executor::spawn(move || {
        let sessions = read(api::authenticated(method, &path, None));

        if let Sessions::Failed(message) = &sessions {
            crate::app::host::log(&format!(
                "Failed to {method} the signed-in devices: {message}"
            ));
        }

        *held() = sessions;
        crate::app::refresh_settings();
    });
}

pub fn load() {
    request("GET", PATH.to_owned());
}

pub fn sign_out(id: &str) {
    request("DELETE", format!("{PATH}/{id}"));
}

pub fn sign_out_others() {
    request("DELETE", PATH.to_owned());
}
