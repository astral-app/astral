use serde::Deserialize;
use serde_json::{Value, json};

use crate::links::{self, Settings};
use crate::login;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    Links {
        urls: Vec<String>,
        #[serde(default)]
        settings: Settings,
    },
    Page {
        url: String,
        #[serde(default)]
        settings: Settings,
        #[serde(default)]
        signing_in: bool,
    },
    DiscordPage {
        url: String,
    },
    CaptureLogin {
        hash: String,
        now: f64,
    },
    RestoreLogin {
        stored: String,
        now: f64,
    },
    LoginRemaining {
        created_at: f64,
        now: f64,
    },
    Handoff {
        token: String,
        key: String,
    },
    LoginStatus {
        event: String,
    },
    PopupChange {
        id: String,
        value: bool,
        show_banner: bool,
        instant_open: bool,
    },
}

fn answer(request: Request) -> Value {
    match request {
        Request::Links { urls, settings } => json!(links::links(&urls, &settings)),
        Request::Page {
            url,
            settings,
            signing_in,
        } => {
            let action = links::page_action(&url, &settings, signing_in);
            json!({ "open": action.open, "redirect": action.redirect, "banner": action.banner })
        }
        Request::DiscordPage { url } => json!(
            crate::url::parse(&url).is_some_and(|parsed| links::is_discord_page(&parsed.host))
        ),
        Request::CaptureLogin { hash, now } => json!(login::capture(&hash, now)),
        Request::RestoreLogin { stored, now } => json!(login::restore(&stored, now)),
        Request::LoginRemaining { created_at, now } => json!(login::remaining(created_at, now)),
        Request::Handoff { token, key } => json!(login::handoff(&token, &key)),
        Request::LoginStatus { event } => json!(login::status(&event)),
        Request::PopupChange {
            id,
            value,
            show_banner,
            instant_open,
        } => {
            let updates: serde_json::Map<String, Value> =
                links::popup_change(&id, value, show_banner, instant_open)
                    .into_iter()
                    .map(|(key, value)| (key, Value::Bool(value)))
                    .collect();
            Value::Object(updates)
        }
    }
}

pub fn handle(request: &str) -> String {
    let reply = match serde_json::from_str::<Request>(request) {
        Ok(request) => json!({ "ok": answer(request) }),
        Err(error) => json!({ "error": error.to_string() }),
    };

    reply.to_string()
}
