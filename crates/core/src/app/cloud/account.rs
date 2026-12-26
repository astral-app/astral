use crate::support::question::{Detail, Question};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::api::{self, ApiError};
use super::local;
use crate::app::host::{self, Reply, Request};
use crate::support::translations::tr;

pub const BUCKET: &str = "astral::account";
pub const AUTHORIZE: u64 = i64::MAX as u64;
const TOKEN_SECRET: &str = "astral::account.token";
const STATE_BYTES: usize = 16;

static TOKEN: Mutex<Option<String>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub image: String,
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub fn current() -> Option<Account> {
    let id = local::text(BUCKET, "id");

    if id.is_empty() || token().is_none() {
        return None;
    }

    Some(Account {
        id,
        name: local::text(BUCKET, "name"),
        image: local::text(BUCKET, "image"),
    })
}

/// The session's token, which the system's secret store holds. One that `settings.toml` still has moves there.
pub fn token() -> Option<String> {
    let mut held = TOKEN.lock().unwrap_or_else(PoisonError::into_inner);

    if held.is_none() {
        let written = local::text(BUCKET, "token");

        *held = if written.is_empty() {
            match host::request(Request::ReadSecret { name: TOKEN_SECRET }) {
                Reply::Text(token) => token,
                _ => None,
            }
        } else {
            keep_secret(&written);
            Some(written)
        }
        .filter(|token| !token.is_empty());
    }

    held.clone()
}

/// Leaves the token in `settings.toml` only where the system keeps no secrets.
fn keep_secret(token: &str) {
    let kept = host::request(Request::WriteSecret {
        name: TOKEN_SECRET,
        value: token,
    })
    .flag();
    local::put(BUCKET, "token", (!kept).then(|| json!(token)));
}

fn forget_token() {
    *TOKEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
    host::request(Request::WriteSecret {
        name: TOKEN_SECRET,
        value: "",
    });
}

fn save(token: &str, user: &Value) {
    *TOKEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(token.to_owned());
    keep_secret(token);
    local::put(BUCKET, "id", Some(json!(text(user, "id"))));
    local::put(BUCKET, "name", Some(json!(text(user, "name"))));
    local::put(BUCKET, "image", Some(json!(text(user, "image"))));
}

fn clear() {
    forget_token();

    for key in ["token", "id", "name", "image", "state"] {
        local::put(BUCKET, key, None);
    }

    super::sessions::forget();
    super::stored_data::forget();
}

pub fn expire() {
    clear();
    super::disconnect();
    crate::app::refresh_settings();
}

fn random_state() -> String {
    let mut bytes = [0u8; STATE_BYTES];

    if let Ok(mut random) = std::fs::File::open("/dev/urandom") {
        let _ = std::io::Read::read_exact(&mut random, &mut bytes);
    }

    crate::support::crypto::hex(&bytes)
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub fn authorize_path(config: &Value, state: &str) -> Option<String> {
    let client = text(config, "clientId");
    let redirect = text(config, "redirectUri");
    let scopes: Vec<&str> = config
        .get("scopes")?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();

    if client.is_empty() || redirect.is_empty() || scopes.is_empty() {
        return None;
    }

    Some(format!(
        "/oauth2/authorize?client_id={client}&response_type=code&scope={}&redirect_uri={}&state={state}",
        encode(&scopes.join(" ")),
        encode(&redirect)
    ))
}

fn query_value(location: &str, wanted: &str) -> Option<String> {
    let query = location.split('#').next()?.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == wanted).then(|| crate::app::links::percent_decoded(value))
    })
}

pub fn code_from(location: &str, state: &str) -> Option<String> {
    (query_value(location, "state")? == state)
        .then(|| query_value(location, "code"))
        .flatten()
}

pub fn sign_in() {
    let question = Question {
        title: tr("ASTRAL_CLOUD_SIGN_IN_TITLE").into(),
        message: tr("ASTRAL_CLOUD_SIGN_IN_MESSAGE").into(),
        icon: "CloudIcon".into(),
        subtitle: "api.astral.llc".into(),
        details: vec![
            Detail::new("UserIcon", tr("ASTRAL_CLOUD_SIGN_IN_IDENTITY")),
            Detail::new("LinkIcon", tr("ASTRAL_CLOUD_SIGN_IN_STORED")),
            Detail::new(
                "res://ic_mana_mobile_phone",
                tr("ASTRAL_CLOUD_SIGN_IN_DEVICE"),
            ),
        ],
        confirm: tr("ASTRAL_CLOUD_SIGN_IN").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };
    crate::app::questions::ask_to(&question, || {
        crate::support::executor::spawn(request_authorization);
    });
}

fn fail(error: &ApiError) {
    crate::app::host::log(&format!(
        "Failed to sign in to the astral cloud: {}",
        error.message
    ));
    super::record_error(&error.message);
    crate::app::refresh_settings();
}

fn request_authorization() {
    let config = match api::call("GET", "/v1/account/oauth", None, None) {
        Ok(config) => config,
        Err(error) => return fail(&error),
    };

    let state = random_state();

    let Some(path) = authorize_path(&config, &state) else {
        return fail(&ApiError::local("the sign-in settings were incomplete"));
    };

    local::put(BUCKET, "state", Some(json!(state)));
    let options = json!({
        "method": "POST",
        "path": path,
        "body": json!({"authorize": true, "permissions": "0", "integration_type": 0}).to_string(),
    });

    if !crate::lua::host::platform_has(crate::lua::host::platform_call::Method::DiscordRequest)
        || matches!(
            crate::lua::host::platform(crate::lua::host::platform_call::Call::DiscordRequest {
                request: AUTHORIZE,
                options: &options
            }),
            crate::lua::host::Platform::Threw | crate::lua::host::Platform::Missing
        )
    {
        fail(&ApiError::local(
            "Discord could not be asked to authorize astral",
        ));
    }
}

pub fn authorized(response: &Value) {
    let state = local::text(BUCKET, "state");
    local::put(BUCKET, "state", None);
    let location = response
        .get("body")
        .and_then(Value::as_str)
        .and_then(|body| serde_json::from_str::<Value>(body).ok())
        .map(|body| text(&body, "location"))
        .unwrap_or_default();

    let Some(code) = code_from(&location, &state).filter(|_| !state.is_empty()) else {
        return fail(&ApiError::local("Discord did not approve the sign-in"));
    };

    crate::support::executor::spawn(move || finish(&code));
}

fn finish(code: &str) {
    match api::call(
        "POST",
        "/v1/account/sign-in",
        Some(&json!({"code": code, "device": crate::app::reports::device_name()})),
        None,
    ) {
        Ok(session) => {
            let token = text(&session, "token");

            let Some(user) = session.get("user").filter(|_| !token.is_empty()) else {
                return fail(&ApiError::local("the server sent no session"));
            };

            save(&token, user);
            super::connect();
            crate::app::refresh_settings();
        }
        Err(error) => fail(&error),
    }
}

pub fn sign_out() {
    let Some(token) = token() else { return };
    clear();
    super::disconnect();
    crate::app::refresh_settings();
    crate::support::executor::spawn(move || {
        if let Err(error) = api::call("DELETE", "/v1/account/session", None, Some(&token)) {
            crate::app::host::log(&format!(
                "Failed to revoke the astral cloud session: {}",
                error.message
            ));
        }
    });
}
