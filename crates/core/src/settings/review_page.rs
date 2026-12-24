use std::sync::Arc;

use serde_json::json;

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, array, capable, catalog_package, host, host_reply,
    mana_asset, page, row, section, string,
};

use super::reviews_page::{REVIEW_LIMIT, finished, review_text};
use crate::app::cloud::account;
use crate::plugins::reviews::{self, Review};
use crate::support::host_callback::Changed;
use crate::support::translations::tr;

pub const ROUTE: &str = "review:";
const REPORT: &str = "report.";

const REASONS: [(&str, &str); 3] = [
    ("spam", "ASTRAL_REVIEW_REPORT_SPAM"),
    ("abuse", "ASTRAL_REVIEW_REPORT_ABUSE"),
    ("off_topic", "ASTRAL_REVIEW_REPORT_OFF_TOPIC"),
];

/// Who looks at a review, which decides what they can do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    SignedOut,
    Reader,
    Reviewer,
    AddonAuthor,
}

#[optimize(size)]
pub fn route(identifier: &str, author: &str) -> String {
    format!("{ROUTE}{identifier}/{author}")
}

#[optimize(size)]
fn viewer(identifier: &str, review: &Review) -> Viewer {
    let Some(account) = account::current() else {
        return Viewer::SignedOut;
    };

    let wrote_addon = catalog_package("plugin", identifier).is_some_and(|package| {
        array(&package, "authors")
            .iter()
            .any(|author| string(author, "id") == account.id)
    });

    if wrote_addon {
        Viewer::AddonAuthor
    } else if review.author_id == account.id {
        Viewer::Reviewer
    } else {
        Viewer::Reader
    }
}

#[optimize(size)]
fn reply_rows(review: &Review) -> Vec<Row> {
    let mut rows = vec![row(
        "reply",
        if review.reply.is_some() {
            tr("ASTRAL_REVIEW_EDIT_REPLY")
        } else {
            tr("ASTRAL_REVIEW_REPLY")
        },
        "res://ic_mana_pencil",
        ROW_ACTION,
    )];

    if review.reply.is_some() {
        rows.push(row(
            "delete-reply",
            tr("ASTRAL_REVIEW_DELETE_REPLY"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ));
    }

    rows
}

#[optimize(size)]
fn report_rows() -> Vec<Row> {
    REASONS
        .iter()
        .map(|(reason, label)| {
            row(
                &format!("{REPORT}{reason}"),
                tr(label),
                "res://ic_mana_flag",
                ROW_ACTION,
            )
        })
        .collect()
}

#[optimize(size)]
pub fn review_sections(review: &Review, viewer: Viewer) -> Page {
    let shown = row("review", &review.author, "res://ic_mana_star", ROW_INFO)
        .subtitle(review_text(review))
        .detail(reviews::stars(review.rating));
    let mut sections = vec![section("", vec![shown])];

    if viewer == Viewer::AddonAuthor {
        sections.push(section(tr("ASTRAL_REVIEW_YOUR_REPLY"), reply_rows(review)));
    }

    let own = account::current().is_some_and(|account| account.id == review.author_id);

    if viewer != Viewer::Reviewer && !own {
        sections.push(section(
            "",
            vec![row(
                "hide",
                tr("ASTRAL_REVIEW_HIDE"),
                &mana_asset("EyeSlashIcon"),
                ROW_ACTION,
            )],
        ));

        let report = if viewer == Viewer::SignedOut {
            vec![row(
                "sign-in",
                tr("ASTRAL_REVIEW_SIGN_IN_TO_REPORT"),
                "res://ic_mana_user",
                ROW_ACTION,
            )]
        } else {
            report_rows()
        };

        sections.push(section(tr("ASTRAL_REVIEW_REPORT"), report));
    }

    page(tr("ASTRAL_REVIEW"), sections)
}

#[optimize(size)]
fn find(target: &str) -> Option<(&str, Review)> {
    let (identifier, author) = target.split_once('/')?;
    let review = reviews::listing(identifier)?
        .reviews
        .into_iter()
        .find(|review| review.author_id == author)?;

    Some((identifier, review))
}

#[optimize(size)]
pub fn model(target: &str) -> Page {
    let Some((identifier, review)) = find(target) else {
        return page(
            tr("ASTRAL_REVIEW"),
            vec![section(
                "",
                vec![row("none", tr("ASTRAL_REVIEW_GONE"), "", ROW_INFO)],
            )],
        );
    };

    review_sections(&review, viewer(identifier, &review))
}

#[optimize(size)]
fn write_reply(identifier: &str, review: Review) {
    if !capable("editText") {
        return;
    }

    let identifier = identifier.to_owned();
    host_reply(
        "editText",
        &json!([
            tr("ASTRAL_REVIEW_REPLY"),
            review.reply.unwrap_or_default(),
            REVIEW_LIMIT
        ]),
        Arc::new(move |edited: Option<String>| {
            if let Some(edited) = edited.filter(|edited| !edited.trim().is_empty()) {
                reviews::reply(&identifier, &review.author_id, edited.trim(), finished);
            }
        }),
    );
}

#[optimize(size)]
fn reported(result: Result<(), String>) {
    if result.is_ok() {
        host(
            "notify",
            &json!([
                tr("ASTRAL_REVIEW_REPORTED"),
                tr("ASTRAL_REVIEW_REPORTED_SUBTITLE")
            ]),
        );
    }

    finished(result);
}

#[optimize(size)]
pub fn action(target: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, review) = find(target)?;

    if let Some((reason, _)) = key
        .strip_prefix(REPORT)
        .and_then(|given| REASONS.iter().find(|(reason, _)| *reason == given))
    {
        reviews::report(identifier, &review.author_id, reason, reported);
        return None;
    }

    match key {
        "sign-in" => account::sign_in(),
        "reply" => write_reply(identifier, review),
        "delete-reply" => reviews::reply(identifier, &review.author_id, "", finished),
        "hide" => {
            reviews::hide_here(identifier, &review.author_id);
            host(
                "notify",
                &json!([
                    tr("ASTRAL_REVIEW_HIDDEN"),
                    tr("ASTRAL_REVIEW_HIDDEN_SUBTITLE")
                ]),
            );
            changed();
        }
        _ => {}
    }

    None
}
