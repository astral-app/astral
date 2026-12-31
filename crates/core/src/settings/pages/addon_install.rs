use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use crate::app::host::{self, Request};
use crate::plugins::addon_archive::{self, Archive};
use crate::plugins::lookalikes;
use crate::plugins::marketplace;
use crate::plugins::repositories::key_label;
use crate::plugins::signers;
use crate::support::translations::{tr, tr_with};

pub const BUTTON: &str = "install-addon";
const SHEET: u64 = crate::app::star_prompt::SHEET - 5;
const LINK: &str = "link";
const CHOOSE_FILE: &str = "choose-file";
const INSTALL: &str = "install";
const ARCHIVE_EXTENSIONS: &str = "zip";

static PENDING_PICK: AtomicU64 = AtomicU64::new(0);
static OFFERED: Mutex<Option<Offer>> = Mutex::new(None);

struct Offer {
    archive: Archive,
    signer: Option<String>,
}

pub fn entry_spec() -> Value {
    json!({
        "title": tr("ASTRAL_INSTALL_ADDON"),
        "subtitle": tr("ASTRAL_INSTALL_ADDON_SUBTITLE"),
        "items": [
            {
                "type": "input",
                "key": "link",
                "action": LINK,
                "placeholder": "https://example.com/plugin.zip",
                "send_label": tr("ASTRAL_INSTALL_ADDON_FETCH"),
            },
        ],
        "footer": [{ "type": "buttons", "buttons": [
            { "label": tr("ASTRAL_INSTALL_ADDON_CHOOSE_FILE"), "action": CHOOSE_FILE },
        ] }],
    })
}

pub fn offer_spec(archive: &Archive, signer: Option<&str>) -> Value {
    let trust = match signer {
        Some(signer) => json!({
            "type": "text",
            "text": format!(
                "{}\n{}",
                tr_with("ASTRAL_LINK_SIGNED_BY", &[("name", signers::label(signer))]),
                key_label(signer),
            ),
            "color": "positive",
        }),
        None => json!({
            "type": "text",
            "text": tr("ASTRAL_INSTALL_ADDON_UNSIGNED"),
            "color": "danger",
        }),
    };

    let takeover = signers::takeover_warning(
        &archive.name(),
        &archive.identifier,
        signer.unwrap_or(signers::UNSIGNED),
    );
    let copied = lookalikes::plugin_warning(&archive.name(), signer);
    let items: Vec<Value> = std::iter::once(trust)
        .chain(
            takeover
                .into_iter()
                .chain(copied)
                .map(|warning| json!({ "type": "text", "text": warning, "color": "danger" })),
        )
        .collect();

    json!({
        "title": tr_with("ASTRAL_LINK_INSTALL_TITLE", &[("name", archive.name())]),
        "subtitle": archive.description(),
        "items": items,
        "footer": [{ "type": "buttons", "buttons": [
            { "label": tr("ASTRAL_LINK_INSTALL"), "action": INSTALL, "style": if signer.is_some() { "primary" } else { "danger" } },
        ] }],
    })
}

fn show_failure(failure: &str) {
    host::toast(tr("ASTRAL_INSTALL_ADDON_FAILED"), failure);
}

fn offer(bytes: &[u8]) {
    let archive = match addon_archive::read(bytes) {
        Ok(archive) => archive,
        Err(failure) => return show_failure(&failure),
    };

    let signer = marketplace::archive_signer(&archive);
    let spec = offer_spec(&archive, signer.as_deref());
    *OFFERED.lock().unwrap_or_else(PoisonError::into_inner) = Some(Offer { archive, signer });

    if !crate::app::phoenix_sheets::update(SHEET, &spec) {
        crate::app::phoenix_sheets::open(SHEET, &spec, events());
    }
}

fn fetch(link: &str) {
    let link = link.trim().to_owned();

    if link.is_empty() {
        return;
    }

    crate::support::executor::spawn(move || match marketplace::fetch_archive(&link) {
        Ok(bytes) => offer(&bytes),
        Err(failure) => show_failure(&failure),
    });
}

fn choose_file() {
    let request = crate::lua::host::NEXT_REQUEST.fetch_add(1, Ordering::Relaxed);
    PENDING_PICK.store(request, Ordering::Relaxed);
    host::request(Request::PickFile {
        request,
        extensions: ARCHIVE_EXTENSIONS,
    });
}

pub fn finish_pick(request: u64, data: Option<&[u8]>, error: Option<&str>) -> bool {
    if request == 0
        || PENDING_PICK
            .compare_exchange(request, 0, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
    {
        return false;
    }

    match (data, error) {
        (Some(data), _) => offer(data),
        (None, Some(error)) => show_failure(error),
        (None, None) => {}
    }

    true
}

fn install_offered() {
    let Some(Offer { archive, signer }) = OFFERED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    else {
        return;
    };

    let Some(root) = marketplace::plugins_root() else {
        return show_failure("the marketplace is not ready");
    };

    let name = archive.name();

    match addon_archive::install(&root, &archive, signer.is_some()) {
        Ok(identifier) => {
            signers::installed(
                &root,
                &identifier,
                signer.as_deref().unwrap_or(signers::UNSIGNED),
            );
            crate::app::phoenix_sheets::close(SHEET);
            super::host("rescan", &json!([]));
            crate::lua::host::emit_event("addons.change");
            crate::settings::navigator::refresh();
            host::toast(&tr_with("ASTRAL_LINK_INSTALLED", &[("name", name)]), "");
        }
        Err(failure) => show_failure(&failure),
    }
}

fn act(action: &str, value: &str) {
    match action {
        LINK => fetch(value),
        CHOOSE_FILE => choose_file(),
        INSTALL => crate::support::executor::spawn(install_offered),
        _ => {}
    }
}

fn events() -> crate::app::phoenix_sheets::EventHandler {
    Arc::new(|action: &str, value: &str, ended: bool| {
        if ended {
            OFFERED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
        } else {
            act(action, value);
        }
    })
}

pub fn open() {
    crate::app::phoenix_sheets::open(SHEET, &entry_spec(), events());
}
