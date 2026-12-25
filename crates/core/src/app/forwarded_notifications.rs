use super::notices::{Notice, announce};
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

pub fn notice(title: &str, message: &str, channel: Option<&str>) -> Notice {
    let plain = Notice {
        title: title.to_owned(),
        body: message.to_owned(),
        ..Notice::default()
    };

    match channel {
        Some(channel) => Notice {
            link: channel_link(channel, ""),
            group: format!("{GROUP}{channel}"),
            ..plain
        },
        None => plain,
    }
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

    announce(&notice(&shown, message, channel.as_deref()));

    true
}
