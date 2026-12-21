use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use super::options::option_row;
use super::{ROW_LINK, flag, latest_astral_version, row, string, version, version_is_newer};
use crate::settings::model::Row;
use crate::support::translations::{tr, tr_with};

const RELEASES: &str = "https://github.com/astral-app/astral/releases";
const SIDELOADER_SHEET: u64 = crate::app::star_prompt::SHEET - 2;
const UPDATES: &str = "updates";
const KEEP_VARIANT: &str = "keepInstalledVariant";
const REACT_NATIVE_BUNDLE: &str = "main.jsbundle";

struct Sideloader {
    name: &'static str,
    detect: &'static str,
    scheme: &'static str,
    link: fn(&str) -> String,
}

const SIDELOADERS: [Sideloader; 4] = [
    Sideloader {
        name: "AltStore",
        detect: "altstore",
        scheme: "altstore-classic://",
        link: |ipa| format!("altstore-classic://install?url={}", url_encode(ipa)),
    },
    Sideloader {
        name: "SideStore",
        detect: "sidestore",
        scheme: "sidestore://",
        link: |ipa| format!("sidestore://install?url={}", url_encode(ipa)),
    },
    Sideloader {
        name: "Feather",
        detect: "feather",
        scheme: "feather://",
        link: |ipa| format!("feather://install/{ipa}"),
    },
    Sideloader {
        name: "RyukSign",
        detect: "ryuksign",
        scheme: "ryuksign://",
        link: |ipa| format!("feather://install/{ipa}"),
    },
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Full,
    Slim,
}

static CHOSEN: Mutex<Option<Variant>> = Mutex::new(None);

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
pub fn release_ipa(version: &str, variant: Variant) -> String {
    let suffix = match variant {
        Variant::Full => "",
        Variant::Slim => "-slim",
    };

    format!("{RELEASES}/download/v{version}/astral-{version}{suffix}.ipa")
}

#[optimize(size)]
pub fn sideloader_links(
    ipa: &str,
    install: &str,
    installed: impl Fn(&str) -> bool,
) -> Vec<(&'static str, String)> {
    let install = install.to_lowercase();
    let (detected, rest): (Vec<&Sideloader>, Vec<&Sideloader>) = SIDELOADERS
        .iter()
        .partition(|app| install.contains(app.detect));
    let (present, missing): (Vec<&Sideloader>, Vec<&Sideloader>) =
        rest.into_iter().partition(|app| installed(app.scheme));

    detected
        .into_iter()
        .chain(present)
        .chain(missing)
        .map(|app| (app.name, (app.link)(ipa)))
        .collect()
}

fn can_open(url: &str) -> bool {
    matches!(
        crate::app::host::request(crate::app::host::Request::CanOpenUrl { url }),
        crate::app::host::Reply::Flag(true)
    )
}

#[optimize(size)]
pub fn installed_variant() -> Variant {
    let slim = std::env::current_exe()
        .ok()
        .and_then(|executable| {
            executable
                .parent()
                .map(|bundle| bundle.join(REACT_NATIVE_BUNDLE))
        })
        .is_some_and(|bundle| !bundle.exists());

    if slim { Variant::Slim } else { Variant::Full }
}

fn keeps_installed_variant() -> bool {
    crate::app::cloud::local::flag(UPDATES, KEEP_VARIANT)
}

fn chosen_variant() -> Variant {
    if keeps_installed_variant() {
        return installed_variant();
    }

    CHOSEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or_else(installed_variant)
}

fn choose(variant: Variant) {
    *CHOSEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(variant);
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

    *CHOSEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
    let install = string(&install, "install");
    let spec = sideloader_spec(&latest, &install);
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if !ended {
                sideloader_action(&latest, &install, action);
            }
        });
    crate::app::phoenix_sheets::open(SIDELOADER_SHEET, &spec, events);
}

fn variant_rows() -> Vec<Value> {
    let keep = keeps_installed_variant();
    let mut rows = Vec::new();

    if !keep {
        let chosen = chosen_variant();
        let installed = installed_variant();
        let label = |variant: Variant, key: &'static str| {
            if variant == installed {
                tr_with(
                    "ASTRAL_UPDATE_VARIANT_INSTALLED",
                    &[("variant", tr(key).to_owned())],
                )
            } else {
                tr(key).to_owned()
            }
        };

        rows.push(option_row(
            "variant.full",
            &label(Variant::Full, "ASTRAL_UPDATE_VARIANT_FULL"),
            None,
            chosen == Variant::Full,
        ));
        rows.push(option_row(
            "variant.slim",
            &label(Variant::Slim, "ASTRAL_UPDATE_VARIANT_SLIM"),
            None,
            chosen == Variant::Slim,
        ));
    }

    rows.push(option_row(
        "variant.keep",
        tr("ASTRAL_UPDATE_KEEP_VARIANT"),
        None,
        keep,
    ));
    rows
}

fn sideloader_spec(latest: &str, install: &str) -> Value {
    let ipa = release_ipa(latest, chosen_variant());
    let mut items = variant_rows();
    items.extend(
        sideloader_links(&ipa, install, can_open)
            .iter()
            .enumerate()
            .map(|(index, (name, _))| {
                option_row(
                    &format!("sideloader.{index}"),
                    &tr_with("ASTRAL_INSTALL_WITH", &[("app", (*name).to_owned())]),
                    None,
                    false,
                )
            }),
    );
    items.push(option_row(
        "sideloader.ipa",
        tr("ASTRAL_DOWNLOAD_IPA"),
        None,
        false,
    ));
    json!({"title": tr_with("ASTRAL_DOWNLOAD_VERSION", &[("version", latest.to_owned())]), "compact": true, "items": items})
}

fn sideloader_action(latest: &str, install: &str, action: &str) {
    match action {
        "variant.full" => choose(Variant::Full),
        "variant.slim" => choose(Variant::Slim),
        "variant.keep" => {
            let keep = !keeps_installed_variant();
            crate::app::cloud::local::put(UPDATES, KEEP_VARIANT, keep.then_some(json!(true)));
        }
        _ => {
            if let Some(choice) = action.strip_prefix("sideloader.") {
                open_choice(latest, install, choice);
            }
            return;
        }
    }

    crate::app::phoenix_sheets::update(SIDELOADER_SHEET, &sideloader_spec(latest, install));
}

fn open_choice(latest: &str, install: &str, choice: &str) {
    let ipa = release_ipa(latest, chosen_variant());
    let url = if choice == "ipa" {
        Some(ipa)
    } else {
        choice.parse::<usize>().ok().and_then(|index| {
            sideloader_links(&ipa, install, can_open)
                .into_iter()
                .nth(index)
                .map(|(_, url)| url)
        })
    };

    if let Some(url) = url {
        crate::app::phoenix_sheets::close(SIDELOADER_SHEET);
        open_url(&url);
    }
}
