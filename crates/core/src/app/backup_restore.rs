use crate::support::question::{Detail, Question};
use std::time::Duration;

use super::host;
use crate::plugins::backup::{Wanted, resolve};
use crate::plugins::marketplace;
use crate::plugins::repositories::{self, Repository};
use crate::support::translations::{tr, tr_with};

const CATALOG_TIMEOUT: Duration = Duration::from_secs(60);
const LISTED_ADDONS: usize = 5;

fn source_details(source: &Repository) -> [Detail; 2] {
    [
        Detail::new(
            "res://ic_mana_link",
            format!("{}: {}", source.name, source.url),
        ),
        Detail::new("res://ic_mana_key", repositories::key_label(&source.key)),
    ]
}

fn ask(sources: Vec<Repository>, unlisted: Vec<Wanted>) {
    let details: Vec<Detail> = sources.iter().flat_map(source_details).collect();
    let question = Question {
        title: tr("ASTRAL_BACKUP_SOURCES_TITLE").into(),
        message: tr("ASTRAL_BACKUP_SOURCES_MESSAGE").into(),
        details,
        confirm: tr("ASTRAL_BACKUP_SOURCES_TRUST").into(),
        cancel: tr("ASTRAL_BACKUP_SOURCES_SKIP").into(),
        ..Question::default()
    };
    super::questions::ask(&question, move |accepted| {
        if accepted {
            trust(&sources);

            if unlisted.is_empty() {
                marketplace::refresh_catalog();
            }
        }

        install_unlisted(unlisted);
    });
}

/// Asks before trusting a backup's repositories, then installs the addons the catalog did not have yet.
pub fn finish(sources: &[Repository], unlisted: Vec<Wanted>) {
    if sources.is_empty() {
        install_unlisted(unlisted);
        return;
    }

    ask(sources.to_vec(), unlisted);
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
