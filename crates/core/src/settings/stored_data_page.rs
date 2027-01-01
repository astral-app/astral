use crate::support::question::Question;
use serde_json::Value;

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, ROW_LINK, local_time, mana_asset, page, row, section,
};

use crate::app::cloud::stored_data::{self, StoredData};
use crate::app::cloud::{self, Pending};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "stored-data";
const DOWNLOAD: &str = "stored-data-download";
const DELETE: &str = "stored-data-delete";
const BADGES: [&str; 3] = ["sponsor", "contributor", "addon_developer"];

#[optimize(size)]
pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_CLOUD_DATA"),
        &mana_asset("CloudIcon"),
        ROW_LINK,
    )
}

fn size(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.len(),
        Value::Object(fields) => fields.len(),
        _ => 0,
    }
}

fn updated(value: &Value) -> String {
    value["updated_at"].as_i64().map_or_else(String::new, |at| {
        tr_with(
            "ASTRAL_CLOUD_DATA_UPDATED",
            &[("date", local_time(at / 1000))],
        )
    })
}

fn synced_addons(document: &Value) -> usize {
    document["addons"]
        .as_object()
        .into_iter()
        .flat_map(|kinds| kinds.values())
        .map(|kind| size(&kind["installs"]))
        .sum()
}

fn synced(document: &Value) -> String {
    if document["sealed"].is_string() {
        tr("ASTRAL_SYNC_LOCK_LOCKED").to_owned()
    } else {
        synced_addons(document).to_string()
    }
}

#[optimize(size)]
fn entry(key: &str, title: &'static str, icon: &str, subtitle: String, detail: String) -> Row {
    row(
        &format!("stored.{key}"),
        tr(title),
        &mana_asset(icon),
        ROW_INFO,
    )
    .subtitle(subtitle)
    .detail(detail)
}

fn badge_count(data: &Value) -> usize {
    BADGES
        .iter()
        .filter(|badge| data["badges"][**badge] == true)
        .count()
}

/// One row for each thing the service keeps, also when it keeps nothing there.
#[optimize(size)]
pub fn rows(data: &Value) -> Vec<Row> {
    let none = || tr("ASTRAL_CLOUD_DATA_NONE").to_owned();
    let count = |key: &str| size(&data[key]).to_string();

    let words = |value: &Value| {
        value
            .as_str()
            .filter(|text| !text.is_empty())
            .map_or_else(none, str::to_owned)
    };

    let workspace = &data["workspace"];

    vec![
        entry(
            "account",
            "ASTRAL_CLOUD_DISCORD_ACCOUNT",
            "UserIcon",
            tr("ASTRAL_CLOUD_DATA_ACCOUNT").to_owned(),
            words(&data["account"]["name"]),
        ),
        entry(
            "devices",
            "ASTRAL_CLOUD_DEVICES",
            "LaptopPhoneIcon",
            tr("ASTRAL_CLOUD_DATA_DEVICES").to_owned(),
            count("devices"),
        ),
        entry(
            "sync",
            "ASTRAL_CLOUD_DATA_SYNC",
            "ArrowsUpDownIcon",
            updated(&data["sync"]),
            synced(&data["sync"]["document"]),
        ),
        entry(
            "copies",
            "ASTRAL_CLOUD_COPIES",
            "ClockIcon",
            tr("ASTRAL_CLOUD_COPIES_DESC").to_owned(),
            count("sync_copies"),
        ),
        entry(
            "workspace",
            "ASTRAL_CLOUD_DATA_STUDIO",
            "PuzzlePieceIcon",
            updated(workspace),
            size(&workspace["state"]["collections"]).to_string(),
        ),
        entry(
            "reviews",
            "ASTRAL_CLOUD_DATA_REVIEWS",
            "ChatDotsIcon",
            String::new(),
            count("reviews"),
        ),
        entry(
            "reports",
            "ASTRAL_CLOUD_DATA_REPORTS",
            "WarningIcon",
            String::new(),
            count("review_reports"),
        ),
        entry(
            "usage",
            "ASTRAL_CLOUD_DATA_HOURS",
            "ClockIcon",
            tr("ASTRAL_CLOUD_DATA_HOURS_DESC").to_owned(),
            (data["usage"]["minutes"].as_u64().unwrap_or(0) / 60).to_string(),
        ),
        entry(
            "github",
            "ASTRAL_CLOUD_DATA_GITHUB",
            "LinkIcon",
            tr("ASTRAL_CLOUD_DATA_GITHUB_DESC").to_owned(),
            words(&data["github_login"]),
        ),
        entry(
            "badges",
            "ASTRAL_CLOUD_DATA_BADGES",
            "CircleCheckIcon",
            String::new(),
            badge_count(data).to_string(),
        ),
        entry(
            "waiting",
            "ASTRAL_CLOUD_DATA_WAITING",
            "LaptopPhoneIcon",
            String::new(),
            count("phone_installs"),
        ),
        entry(
            "support",
            "ASTRAL_CLOUD_DATA_SUPPORT",
            "ChatDotsIcon",
            String::new(),
            count("support_threads"),
        ),
    ]
}

#[optimize(size)]
fn delete_row() -> Row {
    row(
        DELETE,
        tr("ASTRAL_CLOUD_DATA_DELETE"),
        "res://ic_mana_trash",
        ROW_DANGER,
    )
}

#[optimize(size)]
pub fn model() -> Page {
    let current = stored_data::current();

    if current == StoredData::Unknown && cloud::account::current().is_some() {
        stored_data::load();
    }

    let note = |key: &'static str| vec![row("stored.note", tr(key), "", ROW_INFO)];

    let sections = match current {
        StoredData::Unknown if cloud::account::current().is_none() => {
            vec![section("", note("ASTRAL_CLOUD_SYNC_STATUS_SIGNED_OUT"))]
        }
        StoredData::Unknown | StoredData::Loading => {
            vec![section("", note("ASTRAL_CLOUD_DATA_LOADING"))]
        }
        StoredData::Deleting => vec![section("", note("ASTRAL_CLOUD_DATA_DELETING"))],
        StoredData::Failed(message) => vec![section(
            "",
            vec![
                row(
                    "stored.failed",
                    tr("ASTRAL_CLOUD_DATA_FAILED"),
                    "res://ic_mana_warning",
                    ROW_INFO,
                )
                .subtitle(message),
            ],
        )],
        StoredData::Listed(data) => vec![
            section("", rows(&data)),
            section(
                "",
                vec![
                    row(
                        DOWNLOAD,
                        tr("ASTRAL_CLOUD_DATA_DOWNLOAD"),
                        &mana_asset("DownloadIcon"),
                        ROW_ACTION,
                    )
                    .subtitle(tr("ASTRAL_CLOUD_DATA_DOWNLOAD_DESC")),
                    delete_row(),
                ],
            ),
        ],
    };

    page(tr("ASTRAL_CLOUD_DATA"), sections)
}

#[optimize(size)]
fn ask_to_delete() {
    let question = Question {
        title: tr("ASTRAL_CLOUD_DATA_DELETE").into(),
        message: tr("ASTRAL_CLOUD_DATA_DELETE_CONFIRM").into(),
        confirm: tr("ASTRAL_CLOUD_SYNC_DELETE_ACTION").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };

    cloud::ask(Pending::DeleteAccount, &question);
}

#[optimize(size)]
pub fn action(key: &str) -> Option<String> {
    match key {
        DOWNLOAD => stored_data::download(),
        DELETE => ask_to_delete(),
        _ => {}
    }

    None
}
