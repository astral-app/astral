use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::options::option_row;
use super::rebuild;
use super::self_update;
use super::update_route;

use super::{
    ROW_LINK, astral_update_available, earlier_versions, flag, latest_astral_version, row, string,
};

use crate::app::file_offer::Offer;
use crate::app::notices::{Notice, announce};
use crate::app::signer_news;
use crate::app::visibility::{visible, when_visible};
use crate::lua::host::platform_call::Call;
use crate::settings::model::Row;
use crate::support::translations::{tr, tr_with};

pub(super) const RELEASES: &str = "https://github.com/astral-app/astral/releases";
const SIDELOADER_SHEET: u64 = crate::app::star_prompt::SHEET - 2;
const UPDATES: &str = "updates";
const KEEP_VARIANT: &str = "keepInstalledVariant";
const LIVE_CONTAINER_NAME: &str = "LiveContainer";
const REACT_NATIVE_BUNDLE: &str = "main.jsbundle";
const PICKUP_PATIENCE: Duration = Duration::from_secs(60);
const COPY_IDENTIFIER: &str = "identifier.copy";
const SIGNER_NEWS: &str = "signer-news.open";

struct Sideloader {
    name: &'static str,
    detect: &'static str,
    scheme: &'static str,
    link: fn(&str) -> String,
}

const SIDE_STORE: Sideloader = Sideloader {
    name: "SideStore",
    detect: "sidestore",
    scheme: "sidestore://",
    link: |ipa| format!("sidestore://install?url={}", url_encode(ipa)),
};

const ALT_STORE: Sideloader = Sideloader {
    name: "AltStore",
    detect: "altstore",
    scheme: "altstore-classic://",
    link: |ipa| format!("altstore-classic://install?url={}", url_encode(ipa)),
};

const SIDELOADERS: [Sideloader; 3] = [
    ALT_STORE,
    SIDE_STORE,
    Sideloader {
        name: "Feather",
        detect: "feather",
        scheme: "feather://",
        link: |ipa| format!("feather://install/{ipa}"),
    },
];

const LIVE_CONTAINER: Sideloader = Sideloader {
    name: LIVE_CONTAINER_NAME,
    detect: "livecontainer",
    scheme: "livecontainer://",
    link: |ipa| format!("livecontainer://install?url={}", url_encode(ipa)),
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Full,
    Slim,
}

static CHOSEN: Mutex<Option<Variant>> = Mutex::new(None);

#[optimize(size)]
pub(super) fn url_encode(text: &str) -> String {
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

#[derive(Clone, Default)]
pub struct Installed {
    pub signing: String,
    pub live_container: bool,
}

#[optimize(size)]
pub fn sideloader_links(
    ipa: &str,
    install: &Installed,
    installed: impl Fn(&str) -> bool,
) -> Vec<(&'static str, String)> {
    let signing = install.signing.to_lowercase();
    let (detected, rest): (Vec<&Sideloader>, Vec<&Sideloader>) = SIDELOADERS
        .iter()
        .partition(|app| signing.contains(app.detect));
    let (present, missing): (Vec<&Sideloader>, Vec<&Sideloader>) =
        rest.into_iter().partition(|app| installed(app.scheme));

    install
        .live_container
        .then_some(&LIVE_CONTAINER)
        .into_iter()
        .chain(detected)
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

fn bundle_directory() -> Option<PathBuf> {
    let reported = crate::app::reports::bundle_path();

    if !reported.is_empty() {
        return Some(PathBuf::from(reported));
    }

    std::env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(Path::to_path_buf))
}

#[optimize(size)]
pub fn installed_variant() -> Variant {
    static INSTALLED: OnceLock<Variant> = OnceLock::new();

    *INSTALLED.get_or_init(|| {
        let slim =
            bundle_directory().is_some_and(|bundle| !bundle.join(REACT_NATIVE_BUNDLE).exists());

        if slim { Variant::Slim } else { Variant::Full }
    })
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

    if !astral_update_available(&latest) {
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
    crate::lua::host::platform_flag(Call::OpenUrl { url });
}

fn rebuild_source(latest: &str) -> Option<rebuild::Source> {
    let ipa = release_ipa(latest, chosen_variant());

    Some(rebuild::Source {
        file_name: ipa.rsplit('/').next()?.to_owned(),
        ipa,
        bundle: bundle_directory()?,
        discord_build: crate::app::reports::discord_build(),
    })
}

fn redraw(latest: &str, install: &Installed) -> Arc<dyn Fn() + Send + Sync> {
    let latest = latest.to_owned();
    let install = install.clone();

    Arc::new(move || {
        crate::app::phoenix_sheets::update(SIDELOADER_SHEET, &sideloader_spec(&latest, &install));
    })
}

fn check_rebuild(latest: &str, install: &Installed) {
    if let Some(source) = rebuild_source(latest) {
        rebuild::check(source, redraw(latest, install));
    }
}

#[optimize(size)]
pub fn installs_with_side_store(install: &Installed, installed: impl Fn(&str) -> bool) -> bool {
    let signing = install.signing.to_lowercase();
    let from = |app: &Sideloader| signing.contains(app.detect) && installed(app.scheme);

    !install.live_container && from(&SIDE_STORE) && !from(&ALT_STORE)
}

fn share(ipa: &Path) {
    crate::app::host::request(crate::app::host::Request::ShareText {
        text: &format!("file://{}", ipa.display()),
    });
}

#[optimize(size)]
fn open_in_side_store(ipa: &Path) -> std::io::Result<()> {
    let offer = Offer::new(ipa)?;
    let address = offer.address()?;
    let ipa = ipa.to_owned();
    let request = crate::lua::host::next_request();
    crate::lua::host::platform_flag(Call::ContinueWork {
        request,
        title: tr("ASTRAL_REBUILD_KEEP_AWAKE"),
    });
    open_url(&(SIDE_STORE.link)(&address));
    std::thread::spawn(move || {
        let taken = offer.wait_for_pickup(PICKUP_PATIENCE);
        crate::lua::host::platform_flag(Call::EndWork {
            request,
            success: taken,
        });

        if !taken {
            share(&ipa);
        }
    });

    Ok(())
}

fn announce_built(version: &str) {
    if visible() {
        return;
    }

    announce(&Notice {
        title: tr_with("ASTRAL_REBUILD_BUILT", &[("version", version.to_owned())]),
        body: tr("ASTRAL_REBUILD_BUILT_DETAIL").to_owned(),
        ..Notice::default()
    });
}

fn hand_over(ipa: &Path, side_store: bool) {
    crate::app::phoenix_sheets::close(SIDELOADER_SHEET);

    if !side_store || open_in_side_store(ipa).is_err() {
        share(ipa);
    }
}

fn handover_text(install: &Installed) -> &'static str {
    if installs_with_side_store(install, can_open) {
        tr("ASTRAL_REBUILD_HANDOVER_SIDESTORE")
    } else {
        tr("ASTRAL_REBUILD_HANDOVER")
    }
}

#[optimize(size)]
pub(super) fn update_astral() {
    open_version(&latest_astral_version());
}

/// Offers one version of astral: the newest, or an earlier one the person picked.
#[optimize(size)]
pub(super) fn open_version(wanted: &str) {
    let latest = wanted.to_owned();

    if latest.is_empty() {
        return;
    }

    let install = crate::app::reports::install();
    let live_container = flag(&install, "liveContainer");
    let facts = crate::app::reports::environment_facts();

    if let Some(links) = update_route::update_links(&latest, &install, &facts) {
        if let Some(part) = self_update::installed_part(&facts)
            && self_update::open(&latest, &part, links.clone())
        {
            return;
        }

        crate::app::host::request(crate::app::host::Request::OpenFirstUrl { urls: &links });
        return;
    }

    *CHOSEN.lock().unwrap_or_else(PoisonError::into_inner) = None;

    let install = Installed {
        signing: string(&install, "install"),
        live_container,
    };

    rebuild::stop();
    let spec = sideloader_spec(&latest, &install);
    let opened = (latest.clone(), install.clone());
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if ended {
                rebuild::stop();
            } else {
                sideloader_action(&latest, &install, action);
            }
        });

    if crate::app::phoenix_sheets::open(SIDELOADER_SHEET, &spec, events) {
        check_rebuild(&opened.0, &opened.1);
        let redraw = redraw(&opened.0, &opened.1);
        signer_news::refresh(move || redraw());
    }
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

fn full_download_items(ipa: &str, install: &Installed) -> Vec<Value> {
    let mut items = Vec::new();

    if install.live_container {
        items.push(
            json!({"type": "text", "text": tr("ASTRAL_LIVECONTAINER_INSTALL"), "color": "muted"}),
        );
    }

    items.extend(
        sideloader_links(ipa, install, can_open)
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
    items
}

fn identifier_items(install: &Installed) -> Vec<Value> {
    let identifier = crate::app::reports::bundle_identifier();

    if install.live_container || identifier.is_empty() {
        return Vec::new();
    }

    vec![
        json!({"type": "text", "text": tr_with("ASTRAL_UPDATE_SIGN_AS", &[("identifier", identifier)]), "color": "muted"}),
        option_row(
            COPY_IDENTIFIER,
            tr("ASTRAL_UPDATE_COPY_IDENTIFIER"),
            None,
            false,
        ),
    ]
}

fn news_items(install: &Installed) -> Vec<Value> {
    let Some(news) = signer_news::for_signer(&install.signing) else {
        return Vec::new();
    };

    vec![
        json!({"type": "text", "text": format!("{}\n{}", news.shown, news.meaning), "color": "muted"}),
        option_row(SIGNER_NEWS, &news.source, None, false),
    ]
}

fn sideloader_spec(latest: &str, install: &Installed) -> Value {
    let mut items = news_items(install);

    if !rebuild::is_working() {
        items.extend(variant_rows());
    }

    items.extend(rebuild::items(handover_text(install)));

    if rebuild::needs_full_download() {
        items.extend(full_download_items(
            &release_ipa(latest, chosen_variant()),
            install,
        ));
    }

    if rebuild::is_ready() || rebuild::needs_full_download() {
        items.extend(identifier_items(install));
    }

    json!({"title": tr_with("ASTRAL_DOWNLOAD_VERSION", &[("version", latest.to_owned())]), "compact": true, "items": items})
}

fn sideloader_action(latest: &str, install: &Installed, action: &str) {
    match action {
        "variant.full" => choose(Variant::Full),
        "variant.slim" => choose(Variant::Slim),
        "variant.keep" => {
            let keep = !keeps_installed_variant();
            crate::app::cloud::local::put(UPDATES, KEEP_VARIANT, keep.then_some(json!(true)));
        }
        rebuild::RETRY => {}
        COPY_IDENTIFIER => {
            crate::app::host::request(crate::app::host::Request::WriteClipboard {
                value: &crate::app::reports::bundle_identifier(),
            });
            return;
        }
        SIGNER_NEWS => {
            if let Some(news) = signer_news::for_signer(&install.signing) {
                open_url(&news.href);
            }

            return;
        }
        rebuild::START => {
            if let Some(source) = rebuild_source(latest) {
                earlier_versions::installing(latest);
                let side_store = installs_with_side_store(install, can_open);
                let latest = latest.to_owned();
                rebuild::start(source, redraw(&latest, install), move |ipa| {
                    let ipa = ipa.to_owned();
                    announce_built(&latest);
                    when_visible(move || hand_over(&ipa, side_store));
                });
            }

            return;
        }
        _ => {
            if let Some(choice) = action.strip_prefix("sideloader.") {
                open_choice(latest, install, choice);
            }

            return;
        }
    }

    check_rebuild(latest, install);
    redraw(latest, install)();
}

fn open_choice(latest: &str, install: &Installed, choice: &str) {
    let ipa = release_ipa(latest, chosen_variant());

    let link = if choice == "ipa" {
        Some(("", ipa.clone()))
    } else {
        choice.parse::<usize>().ok().and_then(|index| {
            sideloader_links(&ipa, install, can_open)
                .into_iter()
                .nth(index)
        })
    };

    if let Some((name, url)) = link {
        earlier_versions::installing(latest);

        if name == LIVE_CONTAINER_NAME {
            crate::app::host::request(crate::app::host::Request::WriteClipboard { value: &ipa });
        }

        crate::app::phoenix_sheets::close(SIDELOADER_SHEET);
        open_url(&url);
    }
}
