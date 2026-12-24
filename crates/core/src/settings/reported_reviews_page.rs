use super::model::{Page, Row, Section};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, ROW_LINK, catalog_package, page, row, section, string,
};

use super::reviews_page::review_text;
use crate::plugins::reviews::{self, Reported, ReportedReview};
use crate::settings::navigator::refresh;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "reported-reviews";
const HIDE: &str = "hide.";
const KEEP: &str = "keep.";

#[optimize(size)]
pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_REPORTED_REVIEWS"),
        "res://ic_mana_flag",
        ROW_LINK,
    )
}

#[optimize(size)]
fn addon_name(identifier: &str) -> String {
    catalog_package("plugin", identifier)
        .map_or_else(|| identifier.to_owned(), |package| string(&package, "name"))
}

#[optimize(size)]
fn reason_text(reported: &ReportedReview) -> String {
    let reasons: Vec<&str> = reported
        .reasons
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter_map(|reason| match reason {
            "spam" => Some(tr("ASTRAL_REVIEW_REPORT_SPAM")),
            "abuse" => Some(tr("ASTRAL_REVIEW_REPORT_ABUSE")),
            "off_topic" => Some(tr("ASTRAL_REVIEW_REPORT_OFF_TOPIC")),
            _ => None,
        })
        .collect();

    if reported.reports == 0 {
        return tr("ASTRAL_REVIEW_HIDDEN_FOR_EVERYONE").to_owned();
    }

    tr_with(
        "ASTRAL_REVIEW_REPORTS",
        &[
            ("count", reported.reports.to_string()),
            ("reasons", reasons.join(", ")),
        ],
    )
}

#[optimize(size)]
pub fn reported_section(index: usize, reported: &ReportedReview) -> Section {
    let review = &reported.review;
    let shown = row(
        &format!("reported.{index}"),
        &review.author,
        "res://ic_mana_flag",
        ROW_INFO,
    )
    .subtitle(format!(
        "{}\n{}",
        review_text(review),
        reason_text(reported)
    ))
    .detail(reviews::stars(review.rating));
    let keep = row(
        &format!("{KEEP}{index}"),
        tr(if reported.hidden == 0 {
            "ASTRAL_REVIEW_KEEP"
        } else {
            "ASTRAL_REVIEW_SHOW_FOR_EVERYONE"
        }),
        "res://ic_mana_circle_check",
        ROW_ACTION,
    );
    let mut rows = vec![shown, keep];

    if reported.hidden == 0 {
        rows.push(row(
            &format!("{HIDE}{index}"),
            tr("ASTRAL_REVIEW_HIDE_FOR_EVERYONE"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ));
    }

    section(&addon_name(&reported.addon_id), rows)
}

#[optimize(size)]
fn note(title: &str, subtitle: &str) -> Vec<Section> {
    vec![section(
        "",
        vec![row("note", title, "", ROW_INFO).subtitle(subtitle)],
    )]
}

#[optimize(size)]
pub fn model() -> Page {
    let current = reviews::reported();

    if current == Reported::Unknown {
        reviews::load_reported(refresh);
    }

    let sections = match current {
        Reported::Unknown | Reported::Loading => note(tr("ASTRAL_LOADING_REVIEWS"), ""),
        Reported::Failed(message) => note(tr("ASTRAL_REPORTED_REVIEWS_FAILED"), &message),
        Reported::Listed(listed) if listed.is_empty() => {
            note(tr("ASTRAL_REPORTED_REVIEWS_NONE"), "")
        }
        Reported::Listed(listed) => listed
            .iter()
            .enumerate()
            .map(|(index, reported)| reported_section(index, reported))
            .collect(),
    };

    page(tr("ASTRAL_REPORTED_REVIEWS"), sections)
}

#[optimize(size)]
pub fn action(key: &str) -> Option<String> {
    let (index, hidden) = match (key.strip_prefix(HIDE), key.strip_prefix(KEEP)) {
        (Some(index), _) => (index, true),
        (_, Some(index)) => (index, false),
        _ => return None,
    };

    let Reported::Listed(listed) = reviews::reported() else {
        return None;
    };

    let reported = listed.get(index.parse::<usize>().ok()?)?;
    reviews::settle(
        &reported.addon_id,
        &reported.review.author_id,
        hidden,
        refresh,
    );
    refresh();
    None
}
