use serde::{Deserialize, Serialize};

use crate::url::{self, component_encode};

const DEFAULT_SCHEME: &str = "astral";
const MAXIMUM_SCHEME_LENGTH: usize = 128;
const FORBIDDEN_SCHEMES: [&str; 3] = ["javascript", "data", "file"];

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub show_banner: bool,
    pub instant_open: bool,
    pub url_scheme: String,
    pub enable_invites: bool,
    pub enable_users: bool,
    pub enable_channels: bool,
    pub enable_favorites: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            show_banner: true,
            instant_open: false,
            url_scheme: DEFAULT_SCHEME.to_owned(),
            enable_invites: true,
            enable_users: true,
            enable_channels: true,
            enable_favorites: true,
        }
    }
}

pub fn is_discord_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "discord.com"
        || host.ends_with(".discord.com")
        || host == "discord.gg"
        || host.ends_with(".discord.gg")
}

pub fn is_discord_page(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "discord.com" || host.ends_with(".discord.com")
}

pub fn safe_url_scheme(settings: &Settings) -> &str {
    let scheme = settings.url_scheme.trim();
    let mut characters = scheme.chars();
    let valid = scheme.len() <= MAXIMUM_SCHEME_LENGTH
        && characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '.' | '-')
        })
        && !FORBIDDEN_SCHEMES.contains(&scheme.to_ascii_lowercase().as_str());
    if valid { scheme } else { DEFAULT_SCHEME }
}

fn segments(path: &str) -> impl DoubleEndedIterator<Item = &str> {
    path.split('/').filter(|segment| !segment.is_empty())
}

pub fn transform_url(address: &str, settings: &Settings) -> Option<String> {
    let parsed = url::parse(address)?;

    if parsed.scheme != "https" || !is_discord_host(&parsed.host) {
        return None;
    }

    let scheme = safe_url_scheme(settings);
    let path = parsed.path;

    if parsed.host == "discord.gg" || path.starts_with("/invite/") {
        if !settings.enable_invites {
            return None;
        }

        let code = if parsed.host == "discord.gg" {
            segments(path).next()
        } else {
            segments(path).next_back()
        }?;
        return Some(format!(
            "{scheme}://discord.com/invite/{}",
            component_encode(code)
        ));
    }

    let disabled = (path.starts_with("/users/") && !settings.enable_users)
        || (path.starts_with("/channels/") && !settings.enable_channels)
        || (path.starts_with("/favorites/") && !settings.enable_favorites);

    if disabled {
        return None;
    }

    Some(format!(
        "{scheme}://discord.com{path}{}{}",
        parsed.search, parsed.hash
    ))
}

pub struct PageAction {
    pub open: Option<String>,
    pub redirect: bool,
    pub banner: bool,
}

pub fn page_action(address: &str, settings: &Settings, signing_in: bool) -> PageAction {
    let none = PageAction {
        open: None,
        redirect: false,
        banner: false,
    };

    let Some(parsed) = url::parse(address) else {
        return none;
    };

    if signing_in || !is_discord_host(&parsed.host) {
        return none;
    }

    let Some(open) = transform_url(address, settings) else {
        return none;
    };

    let invite = parsed.host == "discord.gg" || parsed.path.starts_with("/invite/");

    PageAction {
        redirect: invite || settings.instant_open,
        banner: settings.show_banner,
        open: Some(open),
    }
}

pub fn links(addresses: &[String], settings: &Settings) -> Vec<Option<String>> {
    addresses
        .iter()
        .map(|address| {
            url::parse(address)
                .filter(|parsed| is_discord_host(&parsed.host))
                .and_then(|_| transform_url(address, settings))
        })
        .collect()
}

pub fn popup_change(
    id: &str,
    value: bool,
    show_banner: bool,
    instant_open: bool,
) -> Vec<(String, bool)> {
    let mut updates = Vec::new();

    if id == "showBanner" && !value && !instant_open {
        updates.push(("instantOpen".to_owned(), true));
    } else if id == "instantOpen" && !value && !show_banner {
        updates.push(("showBanner".to_owned(), true));
    }

    updates.push((id.to_owned(), value));
    updates
}
