use astral_sync_format::EarlierCopy;

use super::model::{Page, Row};
use super::pages::{ROW_INFO, ROW_LINK, local_time, mana_asset, page, row, section, size_text};
use crate::app::cloud::copies::{self, Copies};
use crate::app::cloud::{self, Pending};
use crate::support::question::Question;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "sync-copies";
const GO_BACK: &str = "copy-restore.";

#[optimize(size)]
pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_CLOUD_COPIES"),
        &mana_asset("ClockIcon"),
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_CLOUD_COPIES_DESC"))
}

fn saved_at(copy: &EarlierCopy) -> String {
    local_time(copy.updated_at / 1000)
}

#[optimize(size)]
pub fn rows(copies: &[EarlierCopy]) -> Vec<Row> {
    if copies.is_empty() {
        return vec![
            row("none", tr("ASTRAL_CLOUD_COPIES_NONE"), "", ROW_INFO)
                .subtitle(tr("ASTRAL_CLOUD_COPIES_NONE_DESC")),
        ];
    }

    copies
        .iter()
        .map(|copy| {
            row(
                &format!("copy.{}", copy.revision),
                &saved_at(copy),
                &mana_asset("CloudIcon"),
                ROW_INFO,
            )
            .subtitle(size_text(copy.bytes))
            .button(
                format!("{GO_BACK}{}", copy.revision),
                tr("ASTRAL_CLOUD_COPY_RESTORE"),
                false,
            )
        })
        .collect()
}

#[optimize(size)]
pub fn model() -> Page {
    let current = copies::current();

    if current == Copies::Unknown {
        copies::load();
    }

    let rows = match current {
        Copies::Unknown | Copies::Loading => vec![row(
            "loading",
            tr("ASTRAL_CLOUD_COPIES_LOADING"),
            "",
            ROW_INFO,
        )],
        Copies::Failed(message) => vec![
            row(
                "failed",
                tr("ASTRAL_CLOUD_COPIES_FAILED"),
                "res://ic_mana_warning",
                ROW_INFO,
            )
            .subtitle(message),
        ],
        Copies::Listed(listed) => rows(&listed),
    };

    page(tr("ASTRAL_CLOUD_COPIES"), vec![section("", rows)])
}

#[optimize(size)]
fn ask_to_go_back(revision: u64) {
    let Copies::Listed(listed) = copies::current() else {
        return;
    };
    let Some(copy) = listed.iter().find(|copy| copy.revision == revision) else {
        return;
    };
    let question = Question {
        title: tr("ASTRAL_CLOUD_COPY_RESTORE").into(),
        message: tr_with(
            "ASTRAL_CLOUD_COPY_RESTORE_CONFIRM",
            &[("date", saved_at(copy))],
        ),
        confirm: tr("ASTRAL_CLOUD_COPY_RESTORE").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };
    cloud::ask(Pending::GoBack(revision), &question);
}

#[optimize(size)]
pub fn action(key: &str) -> Option<String> {
    if let Some(revision) = key
        .strip_prefix(GO_BACK)
        .and_then(|revision| revision.parse().ok())
    {
        ask_to_go_back(revision);
    }

    None
}
