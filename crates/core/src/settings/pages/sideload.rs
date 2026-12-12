use std::sync::Arc;

use serde_json::{Value, json};

use super::options::option_row;
use super::{ROW_LINK, flag, latest_astral_version, row, string, version, version_is_newer};
use crate::settings::model::Row;
use crate::support::translations::{tr, tr_with};

const RELEASES: &str = "https://github.com/astral-app/astral/releases";
const SIDELOADER_SHEET: u64 = crate::app::star_prompt::SHEET - 2;

struct Sideloader {
    name: &'static str,
    detect: &'static str,
    link: fn(&str) -> String,
}

const SIDELOADERS: [Sideloader; 3] = [
    Sideloader {
        name: "AltStore",
        detect: "altstore",
        link: |ipa| format!("altstore-classic://install?url={}", url_encode(ipa)),
    },
    Sideloader {
        name: "SideStore",
        detect: "sidestore",
        link: |ipa| format!("sidestore://install?url={}", url_encode(ipa)),
    },
    Sideloader {
        name: "Feather",
        detect: "feather",
        link: |ipa| format!("feather://install/{ipa}"),
    },
];

#[optimize(size)]
fn url_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (byte as char).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[optimize(size)]
pub fn release_ipa(version: &str) -> String {
    format!("{RELEASES}/download/v{version}/astral-{version}.ipa")
}

#[optimize(size)]
pub fn sideloader_links(ipa: &str, install: &str) -> Vec<(&'static str, String)> {
    let install = install.to_lowercase();
    let (detected, rest): (Vec<&Sideloader>, Vec<&Sideloader>) = SIDELOADERS
        .iter()
        .partition(|app| install.contains(app.detect));
    detected
        .into_iter()
        .chain(rest)
        .map(|app| (app.name, (app.link)(ipa)))
        .collect()
}

#[optimize(size)]
pub(super) fn astral_update_rows() -> Vec<Row> {
    let latest = latest_astral_version();

    if !version_is_newer(&latest, &version()) {
        return Vec::new();
    }

    vec![row(
        "astral-update",
        &tr_with("ASTRAL_UPDATE_TO", &[("version", latest)]),
        "res://ic_mana_cloud_download",
        ROW_LINK,
    )]
}

#[optimize(size)]
fn open_url(url: &str) {
    crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::OpenUrl { url });
}

#[optimize(size)]
pub(super) fn update_astral() {
    let latest = latest_astral_version();

    if latest.is_empty() {
        return;
    }

    let install = crate::app::reports::install();

    if flag(&install, "android") || !string(&install, "jailbreak").is_empty() {
        open_url(&format!("{RELEASES}/tag/v{latest}"));
        return;
    }

    let ipa = release_ipa(&latest);
    let links = sideloader_links(&ipa, &string(&install, "install"));
    let mut items: Vec<Value> = links
        .iter()
        .enumerate()
        .map(|(index, (name, _))| {
            option_row(
                &format!("sideloader.{index}"),
                &tr_with("ASTRAL_INSTALL_WITH", &[("app", (*name).to_owned())]),
                None,
                false,
            )
        })
        .collect();
    items.push(option_row(
        "sideloader.ipa",
        tr("ASTRAL_DOWNLOAD_IPA"),
        None,
        false,
    ));
    let spec = json!({"title": tr_with("ASTRAL_DOWNLOAD_VERSION", &[("version", latest)]), "compact": true, "items": items});
    let urls: Vec<String> = links.into_iter().map(|(_, url)| url).collect();
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if ended {
                return;
            }

            let Some(choice) = action.strip_prefix("sideloader.") else {
                return;
            };

            let url = if choice == "ipa" {
                Some(ipa.clone())
            } else {
                choice
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| urls.get(index).cloned())
            };

            if let Some(url) = url {
                crate::app::phoenix_sheets::close(SIDELOADER_SHEET);
                open_url(&url);
            }
        });
    crate::app::phoenix_sheets::open(SIDELOADER_SHEET, &spec, events);
}
