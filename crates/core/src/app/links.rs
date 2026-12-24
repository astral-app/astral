use std::sync::Mutex;

use serde_json::json;

use super::host;
use crate::plugins::repositories::key_label;
use crate::plugins::signers::takeover_warning;
use crate::settings::pages::{install_linked, link_package, linked_installed, parse_setup};
pub use crate::support::bytes::percent_decoded;
use crate::support::translations::{tr, tr_with};

pub const PROMPT: u64 = super::recovery::PROMPT - 1;
const SCHEME: &str = "astral://";
const SETTINGS: &str = "settings";
const SETTINGS_ATTEMPTS: u32 = 20;
const SETTINGS_RETRY: std::time::Duration = std::time::Duration::from_millis(250);
const PRESS_ANSWER: std::time::Duration = std::time::Duration::from_millis(150);
const SCREEN_CHANGE: std::time::Duration = std::time::Duration::from_millis(900);
const SETTINGS_BUTTON: &str = "you_tab_settings_button";
const WAY_TO_SETTINGS: [&str; 3] = [SETTINGS_BUTTON, "you_bar_profile_button", "nav.back"];
const DISCORD_SETTINGS_LINK: &str = "discord://-/settings";
const DISCORD_SETTINGS_ROW: &str = "settings.row.";
const DISCORD_SETTINGS_STEPS: u32 = 5;
const REPOSITORY_ROUTE: &str = "repo/add";
const URL_ROUTE: &str = "install/url";
const DEV_PAIR_ROUTE: &str = "dev/pair";
const SETUP_ROUTE: &str = "setup";
const THEME_ROUTE: &str = "theme";
const SETUP_LISTED: usize = 6;

const KINDS: [&str; 6] = [
    "plugin",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "sound-pack",
];

enum Pending {
    Package(String, String),
    Repository(String, String, String),
    Url(serde_json::Value),
    DevPair(super::dev_relay::Pairing),
    StudioPair(String),
    Setup(Vec<(String, String)>),
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);
static EARLY: Mutex<Option<String>> = Mutex::new(None);

pub fn install_target(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix(SCHEME)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = rest.trim_matches('/').split('/');

    let (Some("install"), Some(kind), Some(identifier), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };

    let valid = !identifier.is_empty()
        && identifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'));

    (KINDS.contains(&kind) && valid).then(|| (kind.to_owned(), identifier.to_owned()))
}

pub fn settings_routes(url: &str) -> Option<Vec<String>> {
    let rest = url.strip_prefix(SCHEME)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = rest
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty());

    if parts.next() != Some(SETTINGS) {
        return None;
    }

    let routes: Vec<String> = parts.map(str::to_owned).collect();

    Some(if routes.is_empty() {
        vec![String::new()]
    } else {
        routes
    })
}

fn open_settings(routes: Vec<String>) {
    open_when_ready(routes, SETTINGS_ATTEMPTS);
}

fn open_when_ready(routes: Vec<String>, attempts: u32) {
    if attempts == 0 {
        return;
    }

    crate::support::executor::after(SETTINGS_RETRY, move || {
        let ready = crate::wire::pages::push_blocker().is_none();

        if !ready || !crate::settings::navigator::open_routes(&routes) {
            walk_to_settings(0, move || open_when_ready(routes, attempts - 1));
        }
    });
}

fn walk_to_settings(step: usize, then: impl FnOnce() + Send + 'static) {
    let way = WAY_TO_SETTINGS
        .iter()
        .map(|&wanted| wanted.to_owned())
        .collect();

    press_first(way, step, move |pressed| {
        if pressed.is_some() {
            crate::support::executor::after(SCREEN_CHANGE, then);
        } else {
            then();
        }
    });
}

fn press_first(
    candidates: Vec<String>,
    step: usize,
    then: impl FnOnce(Option<String>) + Send + 'static,
) {
    let Some(wanted) = candidates.get(step).cloned() else {
        then(None);
        return;
    };

    let count = super::press_outcome::count();
    crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::PressNode {
        wanted: &wanted,
        prefix: false,
        after: 0.0,
        label: "",
    });

    crate::support::executor::after(PRESS_ANSWER, move || {
        if super::press_outcome::matched_since(count) {
            then(Some(wanted));
        } else {
            press_first(candidates, step + 1, then);
        }
    });
}

pub fn discord_settings_page(url: &str) -> Option<String> {
    let rest = url.strip_prefix(DISCORD_SETTINGS_LINK)?;
    let rest = rest.split(['?', '#']).next().unwrap_or_default();

    if !rest.is_empty() && !rest.starts_with('/') {
        return None;
    }

    Some(rest.trim_matches('/').to_owned())
}

pub fn open_discord_settings(page: &str) {
    let row = (!page.is_empty()).then(|| format!("{DISCORD_SETTINGS_ROW}{page}"));
    walk_to_discord_settings(row, DISCORD_SETTINGS_STEPS);
}

fn walk_to_discord_settings(row: Option<String>, steps: u32) {
    if steps == 0 {
        return;
    }

    let candidates = row
        .iter()
        .cloned()
        .chain(WAY_TO_SETTINGS.iter().map(|&wanted| wanted.to_owned()))
        .collect();

    press_first(candidates, 0, move |pressed| {
        let Some(pressed) = pressed else {
            return;
        };

        let arrived = match &row {
            Some(row) => pressed == *row,
            None => pressed == SETTINGS_BUTTON,
        };

        if !arrived {
            crate::support::executor::after(SCREEN_CHANGE, move || {
                walk_to_discord_settings(row, steps - 1);
            });
        }
    });
}

fn route(url: &str) -> Option<&str> {
    let rest = url.strip_prefix(SCHEME)?;

    Some(
        rest.split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_matches('/'),
    )
}

pub fn query(url: &str, name: &str) -> Option<String> {
    let query = url.split_once('?')?.1.split('#').next().unwrap_or_default();

    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| percent_decoded(value))
}

fn handles(url: &str) -> bool {
    install_target(url).is_some()
        || matches!(
            route(url),
            Some(REPOSITORY_ROUTE | URL_ROUTE | DEV_PAIR_ROUTE | SETUP_ROUTE | THEME_ROUTE)
        )
}

pub fn open(url: &str) -> bool {
    if let Some(key) = crate::lua::host::intents::key_of(url) {
        if !crate::settings::pages::everywhere::open_shortcut(key) {
            crate::lua::host::intents::invoke(key);
        }

        return true;
    }

    if let Some(routes) = settings_routes(url) {
        open_settings(routes);
        return true;
    }

    if !handles(url) {
        return false;
    }

    if !super::started() {
        *EARLY
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(url.to_owned());
        return true;
    }

    prompt(url);

    true
}

pub fn open_early() {
    let early = EARLY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();

    if let Some(url) = early {
        prompt(&url);
    }
}

fn confirm(
    title: &str,
    message: &str,
    icon: &str,
    subtitle: &str,
    details: &[serde_json::Value],
    action: &str,
) {
    let spec = json!({
        "title": title,
        "message": message,
        "icon": icon,
        "subtitle": subtitle,
        "details": details,
        "image": "",
        "confirm": action,
        "cancel": tr("ASTRAL_LINK_CANCEL"),
        "destructive": false,
    })
    .to_string();
    super::confirm(PROMPT, &spec);
}

fn set_pending(pending: Pending) {
    *PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(pending);
}

fn prompt_repository(url: &str) {
    let (Some(source), Some(key)) = (query(url, "url"), query(url, "key")) else {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    };

    let name = query(url, "name").unwrap_or_default();

    if !crate::plugins::repositories::valid_url(&source)
        || !crate::plugins::repositories::valid_key(&key)
    {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    }

    let shown = if name.trim().is_empty() {
        source.clone()
    } else {
        name.clone()
    };

    let details = [
        json!({"icon": "res://ic_mana_link", "text": tr_with("ASTRAL_LINK_REPOSITORY_SOURCE", &[("url", source.clone())])}),
        json!({"icon": "res://ic_mana_key", "text": crate::plugins::repositories::key_label(&key)}),
    ];
    set_pending(Pending::Repository(source, key, name));
    confirm(
        &tr_with("ASTRAL_LINK_REPOSITORY_TITLE", &[("name", shown)]),
        tr("ASTRAL_LINK_REPOSITORY_MESSAGE"),
        "res://ic_mana_shop",
        "",
        &details,
        tr("ASTRAL_LINK_REPOSITORY_ADD"),
    );
}

fn prompt_dev_pair(url: &str) {
    if !super::dev_server::developer_mode() {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_DEVELOPER_MODE"), "");
        return;
    }

    if let Some(code) = query(url, "studio") {
        return prompt_studio_pair(code.to_ascii_uppercase());
    }

    let fallback = query(url, "fallback").unwrap_or_default();
    let pairing = query(url, "bridge")
        .zip(query(url, "token"))
        .and_then(|(bridge, token)| super::dev_relay::parse_bridge(&bridge, &fallback, &token));

    let Some(pairing) = pairing else {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_INVALID"), "");
        return;
    };

    let address = format!("{}:{}", pairing.host, pairing.port);
    set_pending(Pending::DevPair(pairing));
    confirm(
        tr("ASTRAL_LINK_DEV_PAIR_TITLE"),
        &tr_with("ASTRAL_LINK_DEV_PAIR_MESSAGE", &[("address", address)]),
        "res://ic_mana_link",
        "",
        &[],
        tr("ASTRAL_LINK_DEV_PAIR"),
    );
}

fn prompt_studio_pair(code: String) {
    if !super::dev_rtc::valid_code(&code) {
        host::toast(tr("ASTRAL_LINK_DEV_PAIR_INVALID"), "");
        return;
    }

    set_pending(Pending::StudioPair(code.clone()));
    confirm(
        tr("ASTRAL_LINK_STUDIO_PAIR_TITLE"),
        &tr_with("ASTRAL_LINK_STUDIO_PAIR_MESSAGE", &[("code", code)]),
        "res://ic_mana_link",
        "",
        &[],
        tr("ASTRAL_LINK_DEV_PAIR"),
    );
}

fn prompt_url(url: &str) {
    let Some(base) = query(url, "url") else {
        host::toast(tr("ASTRAL_LINK_URL_FAILED"), "");
        return;
    };

    crate::support::executor::spawn(move || {
        match crate::plugins::marketplace::probe_url_package(&base) {
            Ok(mut found) => {
                let name = found
                    .package
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let description = found
                    .package
                    .get("description")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let mut details = vec![
                    json!({"icon": "res://ic_mana_shield", "text": tr_with("ASTRAL_LINK_SIGNED_BY", &[("name", found.signer.clone())])}),
                    json!({"icon": "res://ic_mana_key", "text": key_label(&found.key)}),
                ];
                let identifier = found.package["id"].as_str().unwrap_or_default();

                if let Some(warning) = takeover_warning(&name, identifier, &found.key) {
                    details.push(json!({"icon": "res://ic_mana_warning", "text": warning}));
                    found.package["takes_over"] = json!(true);
                }

                set_pending(Pending::Url(found.package));
                confirm(
                    &tr_with("ASTRAL_LINK_INSTALL_TITLE", &[("name", name)]),
                    &description,
                    "res://ic_mana_puzzle_piece",
                    "",
                    &details,
                    tr("ASTRAL_LINK_INSTALL"),
                );
            }
            Err(failure) => host::toast(tr("ASTRAL_LINK_URL_FAILED"), &failure),
        }
    });
}

fn prompt_setup(url: &str) {
    let Some(addons) = parse_setup(url) else {
        host::toast(tr("ASTRAL_SETUP_INVALID"), "");
        return;
    };

    crate::support::executor::spawn(move || {
        let missing: Vec<(String, String, String)> = addons
            .into_iter()
            .filter(|(kind, identifier)| !linked_installed(kind, identifier))
            .filter_map(|(kind, identifier)| {
                link_package(&kind, &identifier).map(|package| (kind, identifier, package.name))
            })
            .collect();

        if missing.is_empty() {
            host::toast(tr("ASTRAL_SETUP_NOTHING_NEW"), "");
            return;
        }

        let mut details: Vec<serde_json::Value> = missing
            .iter()
            .take(SETUP_LISTED)
            .map(|(_, _, name)| json!({"icon": "res://ic_mana_puzzle_piece", "text": name}))
            .collect();

        if missing.len() > SETUP_LISTED {
            details.push(json!({"icon": "res://ic_mana_more_horizontal", "text": tr_with("ASTRAL_SETUP_MORE", &[("count", (missing.len() - SETUP_LISTED).to_string())])}));
        }

        let count = missing.len().to_string();
        set_pending(Pending::Setup(
            missing
                .into_iter()
                .map(|(kind, identifier, _)| (kind, identifier))
                .collect(),
        ));
        confirm(
            &tr_with("ASTRAL_SETUP_TITLE", &[("count", count)]),
            tr("ASTRAL_SETUP_MESSAGE"),
            "res://ic_mana_shop",
            "",
            &details,
            tr("ASTRAL_LINK_INSTALL"),
        );
    });
}

fn install_setup(mut addons: Vec<(String, String)>, installed: usize) {
    let Some((kind, identifier)) = (!addons.is_empty()).then(|| addons.remove(0)) else {
        host::toast(
            &tr_with(
                "ASTRAL_SETUP_INSTALLED",
                &[("count", installed.to_string())],
            ),
            "",
        );
        return;
    };

    let (checked_kind, checked_identifier) = (kind.clone(), identifier.clone());
    let done: crate::support::host_callback::Changed = std::sync::Arc::new(move || {
        let added = usize::from(linked_installed(&checked_kind, &checked_identifier));
        let rest = addons.clone();
        crate::support::executor::spawn(move || install_setup(rest, installed + added));
    });
    install_linked(&kind, &identifier, done);
}

fn prompt(url: &str) {
    match route(url) {
        Some(SETUP_ROUTE) => return prompt_setup(url),
        Some(THEME_ROUTE) => return super::theme_prompt::open_link(url),
        Some(REPOSITORY_ROUTE) => return prompt_repository(url),
        Some(URL_ROUTE) => return prompt_url(url),
        Some(DEV_PAIR_ROUTE) => return prompt_dev_pair(url),
        _ => {}
    }

    let Some((kind, identifier)) = install_target(url) else {
        return;
    };

    let Some(package) = link_package(&kind, &identifier) else {
        host::toast(tr("ASTRAL_LINK_UNKNOWN_ADDON"), &identifier);
        return;
    };

    set_pending(Pending::Package(kind, identifier));
    let details = [
        json!({"icon": "res://ic_mana_shop", "text": tr("ASTRAL_LINK_FROM_MARKETPLACE")}),
        json!({"icon": "res://ic_mana_shield", "text": tr_with("ASTRAL_LINK_SIGNED_BY", &[("name", package.signer)])}),
    ];
    let spec = json!({
        "title": tr_with("ASTRAL_LINK_INSTALL_TITLE", &[("name", package.name)]),
        "message": package.description,
        "icon": package.icon,
        "subtitle": package.byline,
        "details": details,
        "image": "",
        "confirm": tr("ASTRAL_LINK_INSTALL"),
        "cancel": tr("ASTRAL_LINK_CANCEL"),
        "destructive": false,
    })
    .to_string();
    super::confirm(PROMPT, &spec);
}

fn add_repository(url: &str, key: &str, name: &str) {
    let current = crate::plugins::repositories::trusted();

    let Some(updated) = crate::plugins::repositories::added(current, url, key, name) else {
        host::toast(tr("ASTRAL_LINK_REPOSITORY_INVALID"), "");
        return;
    };

    let shown = updated
        .last()
        .map(|repository| repository.name.clone())
        .unwrap_or_default();
    crate::settings::pages::store_value(
        crate::plugins::repositories::SETTING,
        crate::plugins::repositories::encode(&updated),
    );
    crate::plugins::marketplace::refresh_catalog();
    host::toast(
        &tr_with("ASTRAL_LINK_REPOSITORY_ADDED", &[("name", shown)]),
        "",
    );
}

fn install_url_package(package: &serde_json::Value) {
    let name = package
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let identifier = package
        .get("id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let done: crate::support::host_callback::Changed = std::sync::Arc::new(move || {
        let key = if linked_installed("plugin", &identifier) {
            "ASTRAL_LINK_INSTALLED"
        } else {
            "ASTRAL_LINK_INSTALL_FAILED"
        };

        host::toast(&tr_with(key, &[("name", name.clone())]), "");
    });
    crate::settings::pages::install_package(package, "plugin", done);
}

pub fn answered(install: bool) {
    let pending = PENDING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();

    let pending = match pending.filter(|_| install) {
        Some(Pending::Repository(url, key, name)) => return add_repository(&url, &key, &name),
        Some(Pending::Url(package)) => return install_url_package(&package),
        Some(Pending::DevPair(pairing)) => {
            let address = format!("{}:{}", pairing.host, pairing.port);
            super::dev_relay::pair(pairing);
            host::toast(
                &tr_with("ASTRAL_LINK_DEV_PAIRED", &[("address", address)]),
                "",
            );
            return;
        }
        Some(Pending::StudioPair(code)) => {
            super::dev_rtc::pair(code);
            host::toast(tr("ASTRAL_LINK_STUDIO_PAIRING"), "");
            return;
        }
        Some(Pending::Setup(addons)) => {
            crate::support::executor::spawn(move || install_setup(addons, 0));
            return;
        }
        Some(Pending::Package(kind, identifier)) => Some((kind, identifier)),
        None => None,
    };

    if let Some((kind, identifier)) = pending {
        crate::support::executor::spawn(move || {
            let name = link_package(&kind, &identifier)
                .map(|package| package.name)
                .unwrap_or_default();
            let (installed_kind, installed_identifier) = (kind.clone(), identifier.clone());
            let done: crate::support::host_callback::Changed = std::sync::Arc::new(move || {
                let key = if linked_installed(&installed_kind, &installed_identifier) {
                    "ASTRAL_LINK_INSTALLED"
                } else {
                    "ASTRAL_LINK_INSTALL_FAILED"
                };

                host::toast(&tr_with(key, &[("name", name.clone())]), "");
            });
            install_linked(&kind, &identifier, done);
        });
    }
}
