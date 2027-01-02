//! Going back to an earlier beta, and finding the one that broke something by trying the version in the middle.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{
    Changed, ROW_ACTION, ROW_INFO, ROW_LINK, latest_astral_version, page, row, section, sideload,
    version, version_is_newer,
};

use crate::app::cloud::local;
use crate::app::state::app;
use crate::settings::model::{Page, Row, Section};
use crate::support::translations::{tr, tr_with};

pub(super) const ROUTE: &str = "earlier-versions";
const LIST: &str = "https://astral.llc/repo/betas.toml";
const LIST_LIMIT: u64 = 64 << 10;
const BUCKET: &str = "updates";
const CHOSEN: &str = "earlierVersion";
const BROKEN: &str = "searchBroken";
const WORKING: &str = "searchWorking";
const BACKUP: &str = "before-earlier-version.backup";
const GET: &str = "earlier.";
const NEWEST: &str = "earlier-newest";
const RESTORE: &str = "earlier-restore";
const START: &str = "search-start";
const WORKS: &str = "search-works";
const BREAKS: &str = "search-breaks";
const COPY: &str = "search-copy";
const STOP: &str = "search-stop";
const DAY: usize = "2026-12-30".len();

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Beta {
    pub version: String,
    pub date: String,
    pub discord_build: String,
}

#[derive(Default, Deserialize)]
struct Betas {
    #[serde(default)]
    betas: Vec<Beta>,
}

/// The search for the version that broke something: the oldest one known to be broken and the newest known to work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Search {
    pub broken: String,
    pub working: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    Try { version: String, tries: u32 },
    Found,
}

static BETAS: Mutex<Vec<Beta>> = Mutex::new(Vec::new());
static ASKED: AtomicBool = AtomicBool::new(false);

/// The kept betas, newest first.
pub fn listed(list: &str) -> Vec<Beta> {
    let mut betas = toml::from_str::<Betas>(list).unwrap_or_default().betas;
    betas.retain(|beta| semver::Version::parse(&beta.version).is_ok());
    betas.sort_by(|one, other| {
        semver::Version::parse(&other.version)
            .ok()
            .cmp(&semver::Version::parse(&one.version).ok())
    });

    betas
}

impl Search {
    pub fn includes(&self, version: &str) -> bool {
        version_is_newer(&self.broken, version)
            && self
                .working
                .as_deref()
                .is_none_or(|working| version_is_newer(version, working))
    }

    pub fn next(&self, betas: &[Beta]) -> Next {
        let left: Vec<&Beta> = betas
            .iter()
            .filter(|beta| self.includes(&beta.version))
            .collect();

        left.get(left.len() / 2).map_or(Next::Found, |beta| {
            let tries = left.len().ilog2() + 1;

            Next::Try {
                version: beta.version.clone(),
                tries,
            }
        })
    }

    pub fn answered(self, version: &str, works: bool) -> Self {
        if works {
            Self {
                working: Some(version.to_owned()),
                ..self
            }
        } else {
            Self {
                broken: version.to_owned(),
                ..self
            }
        }
    }

    fn saved() -> Option<Self> {
        let broken = local::text(BUCKET, BROKEN);

        (!broken.is_empty()).then(|| Self {
            broken,
            working: Some(local::text(BUCKET, WORKING)).filter(|working| !working.is_empty()),
        })
    }

    fn save(search: Option<&Self>) {
        local::put(BUCKET, BROKEN, search.map(|search| json!(search.broken)));
        local::put(
            BUCKET,
            WORKING,
            search
                .and_then(|search| search.working.as_ref())
                .map(|working| json!(working)),
        );
    }
}

fn betas() -> Vec<Beta> {
    BETAS.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub(super) fn refresh(changed: Changed) {
    ASKED.store(true, Ordering::Relaxed);

    crate::support::executor::spawn(move || {
        let Some(list) = crate::network::http::fetch_redirected(LIST, LIST_LIMIT) else {
            return;
        };

        *BETAS.lock().unwrap_or_else(PoisonError::into_inner) =
            listed(&String::from_utf8_lossy(&list));
        changed();
    });
}

/// Whether the person went back to the version that runs, so newer ones are not offered until they leave it.
pub(super) fn stays() -> bool {
    let chosen = local::text(BUCKET, CHOSEN);

    !chosen.is_empty() && chosen == version()
}

fn backup_file() -> Option<PathBuf> {
    app().map(|current| Path::new(&current.state).join(BACKUP))
}

fn back_up() {
    let (Some(current), Some(file)) = (app(), backup_file()) else {
        return;
    };

    if stays() {
        return;
    }

    let backup = crate::app::theme::export_backup(current);

    if backup.is_empty() || !crate::support::files::write_atomically(&file, backup.as_bytes()) {
        crate::app::host::log(&format!("Failed to write {}", file.display()));
    }
}

/// Remembers which version is about to be installed, and keeps the settings as they are now before an earlier one.
pub(super) fn installing(wanted: &str) {
    if version_is_newer(&latest_astral_version(), wanted) {
        back_up();
        local::put(BUCKET, CHOSEN, Some(json!(wanted)));
    } else {
        local::put(BUCKET, CHOSEN, None);
    }
}

fn restore() {
    let (Some(current), Some(file)) = (app(), backup_file()) else {
        return;
    };

    let Ok(backup) = std::fs::read_to_string(&file) else {
        return;
    };

    match crate::app::theme::apply_backup(current, &backup) {
        Some(problem) => crate::app::host::toast(tr("ASTRAL_EARLIER_RESTORE"), &problem),
        None => {
            let _ = std::fs::remove_file(file);
        }
    }
}

pub(super) fn link_row() -> Row {
    let link = row(
        ROUTE,
        tr("ASTRAL_EARLIER_VERSIONS"),
        "res://ic_mana_retry",
        ROW_LINK,
    );

    if stays() {
        link.subtitle(tr("ASTRAL_EARLIER_PAUSED"))
    } else {
        link
    }
}

fn answer_rows(installed: &str) -> Vec<Row> {
    let question = tr_with(
        "ASTRAL_SEARCH_QUESTION",
        &[("version", installed.to_owned())],
    );

    vec![
        row("search-question", &question, "", ROW_INFO),
        row(
            WORKS,
            tr("ASTRAL_SEARCH_WORKS"),
            "res://ic_mana_circle_check",
            ROW_ACTION,
        ),
        row(
            BREAKS,
            tr("ASTRAL_SEARCH_BREAKS"),
            "res://ic_mana_warning",
            ROW_ACTION,
        ),
    ]
}

fn found_rows(search: &Search) -> Vec<Row> {
    let title = tr_with("ASTRAL_SEARCH_FOUND", &[("version", search.broken.clone())]);
    let subtitle = search.working.as_ref().map_or_else(
        || tr("ASTRAL_SEARCH_OLDEST").to_owned(),
        |working| tr_with("ASTRAL_SEARCH_LAST_GOOD", &[("version", working.clone())]),
    );

    vec![
        row("search-found", &title, "res://ic_mana_flag", ROW_INFO).subtitle(subtitle),
        row(
            COPY,
            tr("ASTRAL_SEARCH_COPY"),
            "res://ic_mana_copy",
            ROW_ACTION,
        ),
    ]
}

fn search_rows(betas: &[Beta]) -> Vec<Row> {
    let Some(search) = Search::saved() else {
        return vec![
            row(
                START,
                tr("ASTRAL_SEARCH_START"),
                "res://ic_mana_magnifying_glass",
                ROW_ACTION,
            )
            .subtitle(tr("ASTRAL_SEARCH_START_SUBTITLE")),
        ];
    };

    let installed = version();

    let mut rows = if search.includes(&installed) {
        answer_rows(&installed)
    } else {
        match search.next(betas) {
            Next::Found => found_rows(&search),
            Next::Try { version, tries } => vec![
                row(
                    &format!("{GET}{version}"),
                    &tr_with("ASTRAL_SEARCH_TRY", &[("version", version.clone())]),
                    "res://ic_mana_download",
                    ROW_LINK,
                )
                .subtitle(tr_with(
                    "ASTRAL_SEARCH_TRIES",
                    &[("count", tries.to_string())],
                )),
            ],
        }
    };

    rows.push(row(
        STOP,
        tr("ASTRAL_SEARCH_STOP"),
        "res://ic_mana_x_large",
        ROW_ACTION,
    ));

    rows
}

/// When a beta came out, and that another Discord inside it needs the whole download.
pub fn about(beta: &Beta, discord_build: &str) -> String {
    let day = beta.date.get(..DAY).unwrap_or(&beta.date);

    if beta.discord_build == discord_build {
        day.to_owned()
    } else {
        format!("{day} · {}", tr("ASTRAL_EARLIER_OTHER_DISCORD"))
    }
}

fn version_rows(betas: &[Beta]) -> Vec<Row> {
    let installed = version();
    let discord_build = crate::app::reports::discord_build();

    if betas.is_empty() {
        return vec![row(
            "earlier-none",
            tr("ASTRAL_EARLIER_NONE"),
            "res://ic_mana_circle_information",
            ROW_INFO,
        )];
    }

    betas
        .iter()
        .map(|beta| {
            let runs = beta.version == installed;
            let built = row(
                &format!("{GET}{}", beta.version),
                &format!("astral {}", beta.version),
                "",
                if runs { ROW_INFO } else { ROW_LINK },
            )
            .subtitle(about(beta, &discord_build));

            if runs {
                built.detail(tr("ASTRAL_INSTALLED"))
            } else {
                built
            }
        })
        .collect()
}

fn return_rows() -> Vec<Row> {
    let mut rows = Vec::new();

    if stays() {
        let title = tr_with(
            "ASTRAL_EARLIER_NEWEST",
            &[("version", latest_astral_version())],
        );
        rows.push(row(NEWEST, &title, "res://ic_mana_download", ROW_LINK));
    } else if backup_file().is_some_and(|file| file.is_file()) {
        rows.push(
            row(
                RESTORE,
                tr("ASTRAL_EARLIER_RESTORE"),
                "res://ic_mana_retry",
                ROW_ACTION,
            )
            .subtitle(tr("ASTRAL_EARLIER_RESTORE_SUBTITLE")),
        );
    }

    rows
}

/// Loads the list for a page that a link opened, which no press loaded it for.
fn load_once() {
    if !ASKED.load(Ordering::Relaxed) {
        refresh(Arc::new(crate::settings::navigator::refresh));
    }
}

pub(super) fn model() -> Page {
    load_once();

    let betas = betas();
    let sections: Vec<Section> = [
        section("", return_rows()),
        section(tr("ASTRAL_SEARCH_TITLE"), search_rows(&betas)),
        section(tr("ASTRAL_EARLIER_VERSIONS"), version_rows(&betas)),
    ]
    .into_iter()
    .filter(|section| !section.rows.is_empty())
    .collect();

    page(tr("ASTRAL_EARLIER_VERSIONS"), sections)
}

fn answer(works: bool) {
    let answered = Search::saved().map(|search| search.answered(&version(), works));
    Search::save(answered.as_ref());
}

/// What to paste into a bug report once the search is over.
pub fn report_line(search: &Search, discord_build: &str) -> String {
    let working = search
        .working
        .as_ref()
        .map(|working| format!(", works in astral {working}"))
        .unwrap_or_default();

    format!(
        "Broken since astral {}{working}. Discord build {discord_build}.",
        search.broken
    )
}

fn copy_report() {
    let Some(search) = Search::saved() else {
        return;
    };

    crate::app::host::request(crate::app::host::Request::WriteClipboard {
        value: &report_line(&search, &crate::app::reports::discord_build()),
    });
}

pub(super) fn action(key: &str) {
    match key {
        NEWEST => sideload::open_version(&latest_astral_version()),
        RESTORE => restore(),
        START => Search::save(Some(&Search {
            broken: version(),
            working: None,
        })),
        WORKS => answer(true),
        BREAKS => answer(false),
        COPY => copy_report(),
        STOP => Search::save(None),
        _ => {
            if let Some(version) = key.strip_prefix(GET) {
                sideload::open_version(version);
            }
        }
    }
}
