use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::json;

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, ROW_LINK, ROW_SELECTED, capable, host, host_reply,
    installed_version, page, row, section,
};

use crate::app::cloud::account;
use crate::plugins::reviews::{self, Listing, MAX_RATING, Review};
use crate::support::host_callback::Changed;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "reviews:";
const RATE_PREFIX: &str = "rate.";
const REVIEW_PREFIX: &str = "review.";
const SHOW_HIDDEN: &str = "show-hidden";
pub(super) const REVIEW_LIMIT: usize = 1000;
const DEFAULT_AVATAR: &str = "res://ic_mana_user";

static LOADING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

#[optimize(size)]
fn loading() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    LOADING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[optimize(size)]
pub(super) fn finished(result: Result<(), String>) {
    if let Err(message) = result {
        host("notify", &json!([tr("ASTRAL_REVIEWS"), message]));
    }

    crate::settings::navigator::refresh();
}

#[optimize(size)]
fn load_once(identifier: &str) {
    if !loading().insert(identifier.to_owned()) {
        return;
    }

    let owned = identifier.to_owned();
    reviews::load(identifier, move |result| {
        if result.is_err() {
            reviews::remember_listing(&owned, Listing::default());
        }

        loading().remove(&owned);
        finished(result);
    });
}

#[optimize(size)]
pub fn summary_text(identifier: &str) -> String {
    reviews::rating(identifier).map_or_else(|| tr("ASTRAL_NO_RATINGS").to_owned(), reviews::summary)
}

#[optimize(size)]
pub fn open_row(identifier: &str) -> Row {
    row(
        "reviews",
        tr("ASTRAL_RATINGS_AND_REVIEWS"),
        "res://ic_mana_star",
        ROW_LINK,
    )
    .detail(summary_text(identifier))
}

#[optimize(size)]
fn summary_rows(listing: &Listing) -> Vec<Row> {
    let (title, subtitle) = if listing.rating.count == 0 {
        (tr("ASTRAL_NO_RATINGS").to_owned(), String::new())
    } else {
        (
            format!("★ {:.1}", listing.rating.average),
            tr_with(
                "ASTRAL_RATING_COUNT",
                &[("count", listing.rating.count.to_string())],
            ),
        )
    };

    vec![row("summary", &title, "res://ic_mana_star", ROW_INFO).subtitle(subtitle)]
}

#[optimize(size)]
fn rating_rows(own: Option<&Review>) -> Vec<Row> {
    if account::current().is_none() {
        return vec![row(
            "sign-in",
            tr("ASTRAL_SIGN_IN_TO_RATE"),
            "res://ic_mana_user",
            ROW_ACTION,
        )];
    }

    let chosen = own.map_or(0, |review| review.rating);
    let mut rows: Vec<Row> = (1..=MAX_RATING)
        .rev()
        .map(|stars| {
            let kind = if stars == chosen {
                ROW_SELECTED
            } else {
                ROW_ACTION
            };

            row(
                &format!("{RATE_PREFIX}{stars}"),
                &reviews::stars(stars),
                "",
                kind,
            )
        })
        .collect();

    if let Some(own) = own {
        let title = if own.body.is_empty() {
            tr("ASTRAL_WRITE_REVIEW")
        } else {
            tr("ASTRAL_EDIT_REVIEW")
        };

        rows.push(row("write", title, "res://ic_mana_pencil", ROW_ACTION));
        rows.push(row(
            "delete",
            tr("ASTRAL_DELETE_REVIEW"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ));
    }

    rows
}

#[optimize(size)]
fn review_row(index: usize, review: &Review) -> Row {
    let icon = review
        .image
        .clone()
        .filter(|image| !image.is_empty())
        .unwrap_or_else(|| DEFAULT_AVATAR.to_owned());

    row(
        &format!("{REVIEW_PREFIX}{index}"),
        &review.author,
        &icon,
        ROW_LINK,
    )
    .subtitle(review_text(review))
    .detail(reviews::stars(review.rating))
}

#[optimize(size)]
pub fn review_text(review: &Review) -> String {
    let date = super::pages::local_time(review.updated_at / 1000);
    let version = review
        .version
        .as_ref()
        .map(|version| format!("v{version} · "))
        .unwrap_or_default();
    let mut lines = vec![format!("{version}{date}")];

    if !review.body.is_empty() {
        lines.insert(0, review.body.clone());
    }

    if let Some(reply) = &review.reply {
        let text = if review.changed_after_reply() {
            "ASTRAL_REVIEW_REPLY_BEFORE"
        } else {
            "ASTRAL_REVIEW_REPLY_FROM"
        };

        lines.push(tr_with(
            text,
            &[
                ("name", review.reply_author.clone().unwrap_or_default()),
                ("reply", reply.clone()),
            ],
        ));
    }

    lines.join("\n")
}

#[optimize(size)]
fn review_rows(identifier: &str, listing: &Listing) -> Vec<Row> {
    let hidden = reviews::hidden_here(identifier);
    let mut list: Vec<Row> = listing
        .reviews
        .iter()
        .enumerate()
        .filter(|(_, review)| !hidden.contains(&review.author_id))
        .map(|(index, review)| review_row(index, review))
        .collect();

    if list.is_empty() {
        list.push(row("none", tr("ASTRAL_NO_REVIEWS"), "", ROW_INFO));
    }

    if !hidden.is_empty() {
        list.push(
            row(
                SHOW_HIDDEN,
                tr("ASTRAL_REVIEWS_SHOW_HIDDEN"),
                "res://ic_mana_eye",
                ROW_ACTION,
            )
            .detail(hidden.len().to_string()),
        );
    }

    list
}

#[optimize(size)]
pub fn model(identifier: &str) -> Page {
    let Some(listing) = reviews::listing(identifier) else {
        load_once(identifier);
        return page(
            tr("ASTRAL_RATINGS_AND_REVIEWS"),
            vec![section(
                "",
                vec![row("loading", tr("ASTRAL_LOADING_REVIEWS"), "", ROW_INFO)],
            )],
        );
    };

    let own = account::current().and_then(|account| reviews::own_review(&listing, &account.id));
    let mut sections = vec![
        section("", summary_rows(&listing)),
        section(tr("ASTRAL_YOUR_RATING"), rating_rows(own.as_ref())),
        section(tr("ASTRAL_REVIEWS"), review_rows(identifier, &listing)),
    ];

    if listing.moderator {
        sections.push(section("", vec![super::reported_reviews_page::open_row()]));
    }

    page(tr("ASTRAL_RATINGS_AND_REVIEWS"), sections)
}

#[optimize(size)]
fn own_review(identifier: &str) -> Option<Review> {
    let account = account::current()?;
    reviews::listing(identifier).and_then(|listing| reviews::own_review(&listing, &account.id))
}

#[optimize(size)]
fn version(identifier: &str) -> Option<String> {
    installed_version(identifier, "plugin").filter(|version| !version.is_empty())
}

#[optimize(size)]
fn write(identifier: &str, changed: &Changed) {
    let Some(own) = own_review(identifier).filter(|_| capable("editText")) else {
        return;
    };

    let identifier = identifier.to_owned();
    let changed = changed.clone();
    host_reply(
        "editText",
        &json!([tr("ASTRAL_WRITE_REVIEW"), own.body, REVIEW_LIMIT]),
        Arc::new(move |edited: Option<String>| {
            if let Some(edited) = edited {
                reviews::submit(
                    &identifier,
                    own.rating,
                    edited.trim(),
                    version(&identifier).as_deref(),
                    finished,
                );
            }

            changed();
        }),
    );
}

#[optimize(size)]
pub fn action(identifier: &str, key: &str, changed: &Changed) -> Option<String> {
    if let Some(stars) = key
        .strip_prefix(RATE_PREFIX)
        .and_then(|stars| stars.parse::<u8>().ok())
    {
        let body = own_review(identifier)
            .map(|review| review.body)
            .unwrap_or_default();
        reviews::submit(
            identifier,
            stars.clamp(1, MAX_RATING),
            &body,
            version(identifier).as_deref(),
            finished,
        );
        return None;
    }

    if let Some(review) = key
        .strip_prefix(REVIEW_PREFIX)
        .and_then(|index| index.parse::<usize>().ok())
        .and_then(|index| reviews::listing(identifier)?.reviews.into_iter().nth(index))
    {
        return Some(super::review_page::route(identifier, &review.author_id));
    }

    match key {
        "sign-in" => account::sign_in(),
        "write" => write(identifier, changed),
        "delete" => reviews::remove(identifier, finished),
        SHOW_HIDDEN => {
            reviews::show_all_here(identifier);
            changed();
        }
        super::reported_reviews_page::ROUTE => {
            reviews::forget_reported();
            return Some(super::reported_reviews_page::ROUTE.to_owned());
        }
        _ => {}
    }

    None
}
