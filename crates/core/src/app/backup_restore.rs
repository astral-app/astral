use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::json;

use super::host;
use crate::plugins::backup::{Wanted, resolve};
use crate::plugins::marketplace;
use crate::plugins::repositories::{self, Repository};
use crate::support::translations::{tr, tr_with};

pub const PROMPT: u64 = super::recovery::PROMPT - 9;
const CATALOG_TIMEOUT: Duration = Duration::from_secs(60);
const LISTED_ADDONS: usize = 5;

struct Pending {
    sources: Vec<Repository>,
    unlisted: Vec<Wanted>,
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn source_details(source: &Repository) -> [serde_json::Value; 2] {
    [
        json!({"icon": "res://ic_mana_link", "text": format!("{}: {}", source.name, source.url)}),
        json!({"icon": "res://ic_mana_key", "text": repositories::key_label(&source.key)}),
    ]
}

fn ask(sources: &[Repository]) {
    let details: Vec<serde_json::Value> = sources.iter().flat_map(source_details).collect();
    let spec = json!({
        "title": tr("ASTRAL_BACKUP_SOURCES_TITLE"),
        "message": tr("ASTRAL_BACKUP_SOURCES_MESSAGE"),
        "details": details,
        "image": "",
        "confirm": tr("ASTRAL_BACKUP_SOURCES_TRUST"),
        "cancel": tr("ASTRAL_BACKUP_SOURCES_SKIP"),
        "destructive": false,
    });
    super::confirm(PROMPT, &spec.to_string());
}

/// Asks before trusting a backup's repositories, then installs the addons the catalog did not have yet.
pub fn finish(sources: Vec<Repository>, unlisted: Vec<Wanted>) {
    if sources.is_empty() {
        install_unlisted(unlisted);
        return;
    }

    *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Pending {
        sources: sources.clone(),
        unlisted,
    });
    ask(&sources);
}

fn trust(sources: &[Repository]) {
    let trusted = sources
        .iter()
        .fold(repositories::trusted(), |current, source| {
            repositories::added(current.clone(), &source.url, &source.key, &source.name)
                .unwrap_or(current)
        });
    crate::settings::pages::store_value(repositories::SETTING, repositories::encode(&trusted));
}

pub fn answered(accepted: bool) {
    let Some(pending) = PENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    else {
        return;
    };

    if accepted {
        trust(&pending.sources);

        if pending.unlisted.is_empty() {
            marketplace::refresh_catalog();
        }
    }

    install_unlisted(pending.unlisted);
}

fn install_unlisted(unlisted: Vec<Wanted>) {
    if unlisted.is_empty() {
        return;
    }

    crate::support::executor::spawn(move || {
        marketplace::refresh_catalog_and_wait(CATALOG_TIMEOUT);
        let (installs, unknown) = resolve(unlisted, &marketplace::current_catalog());
        super::theme::install_restored(&installs);

        if !unknown.is_empty() {
            host::toast(
                &tr_with(
                    "ASTRAL_BACKUP_NOT_FOUND",
                    &[("count", unknown.len().to_string())],
                ),
                &named(&unknown),
            );
        }
    });
}

fn named(addons: &[Wanted]) -> String {
    addons
        .iter()
        .take(LISTED_ADDONS)
        .map(|addon| addon.id.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}
