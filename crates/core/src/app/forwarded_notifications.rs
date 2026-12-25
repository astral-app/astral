use serde_json::{Value, json};

use super::host::{self, Request};
use super::visibility::visible;
use crate::lua::host::api::channel_link;

pub const SETTING: &str = "forward-notifications";
const GROUP: &str = "astral/";
const SEPARATOR: &str = " · ";

pub fn enabled() -> bool {
    crate::settings::pages::stored_value(SETTING)
        .and_then(|value| value.as_bool())
        .unwrap_or_default()
}

pub fn title_of(title: &str, subtitle: &str) -> String {
    [title.trim(), subtitle.trim()]
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(SEPARATOR)
}

pub fn payload(message: &str, channel: Option<&str>) -> Value {
    let mut payload = json!({ "body": message });

    if let Some(channel) = channel {
        payload["link"] = json!(channel_link(channel, ""));
        payload["group"] = json!(format!("{GROUP}{channel}"));
    }

    payload
}

/// Shows a notification of the Discord app as astral's own; returns false while the setting is off.
pub fn receive(title: &str, subtitle: &str, message: &str) -> bool {
    if !enabled() {
        return false;
    }

    let shown = title_of(title, subtitle);

    if visible() || shown.is_empty() {
        return true;
    }

    let channel = crate::discord::chat_names::chat(title, subtitle);

    host::request(Request::Notify {
        delay_ms: 0,
        title: &shown,
        payload: &payload(message, channel.as_deref()).to_string(),
    });

    true
}
