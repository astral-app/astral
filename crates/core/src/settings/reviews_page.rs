use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value, json};

use super::pages::{
    ROW_ACTION, ROW_DANGER, ROW_INFO, ROW_SELECTED, capable, host, host_reply, page, row, section,
    with,
};
use crate::app::cloud::account;
use crate::plugins::reviews::{self, Listing, MAX_RATING, Review};
use crate::support::host_callback::Changed;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "reviews:";
const RATE_PREFIX: &str = "rate.";
const REVIEW_LIMIT: usize = 1000;
const DEFAULT_AVATAR: &str = "res://ic_mana_user";

static LOADING: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

#[optimize(size)]
fn loading() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    LOADING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[optimize(size)]
fn finished(result: Result<(), String>) {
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
pub fn open_row(identifier: &str) -> Value {
    with(
        row(
            "reviews",
            tr("ASTRAL_RATINGS_AND_REVIEWS"),
            "res://ic_mana_star",
            super::pages::ROW_LINK,
        ),
        json!({"detail": summary_text(identifier)}),
    )
}

#[optimize(size)]
fn summary_rows(listing: &Listing) -> Vec<Value> {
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

    vec![with(
        row("summary", &title, "res://ic_mana_star", ROW_INFO),
        json!({"subtitle": subtitle}),
    )]
}

#[optimize(size)]
fn rating_rows(own: Option<&Review>) -> Vec<Value> {
    if account::current().is_none() {
        return vec![row(
            "sign-in",
            tr("ASTRAL_SIGN_IN_TO_RATE"),
            "res://ic_mana_user",
            ROW_ACTION,
        )];
    }

    let chosen = own.map_or(0, |review| review.rating);
    let mut rows: Vec<Value> = (1..=MAX_RATING)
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
fn review_row(index: usize, review: &Review) -> Value {
    let icon = review
        .image
        .clone()
        .filter(|image| !image.is_empty())
        .unwrap_or_else(|| DEFAULT_AVATAR.to_owned());
    let date = super::pages::local_time(review.updated_at / 1000);
    let subtitle = if review.body.is_empty() {
        date
    } else {
        format!("{}\n{date}", review.body)
    };

    with(
        row(&format!("review.{index}"), &review.author, &icon, ROW_INFO),
        json!({"subtitle": subtitle, "detail": reviews::stars(review.rating)}),
    )
}

#[optimize(size)]
pub fn model(identifier: &str) -> Value {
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
    let mut list: Vec<Value> = listing
        .reviews
        .iter()
        .enumerate()
        .map(|(index, review)| review_row(index, review))
        .collect();

    if list.is_empty() {
        list.push(row("none", tr("ASTRAL_NO_REVIEWS"), "", ROW_INFO));
    }

    page(
        tr("ASTRAL_RATINGS_AND_REVIEWS"),
        vec![
            section("", summary_rows(&listing)),
            section(tr("ASTRAL_YOUR_RATING"), rating_rows(own.as_ref())),
            section(tr("ASTRAL_REVIEWS"), list),
        ],
    )
}

#[optimize(size)]
fn own_review(identifier: &str) -> Option<Review> {
    let account = account::current()?;
    reviews::listing(identifier).and_then(|listing| reviews::own_review(&listing, &account.id))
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
                reviews::submit(&identifier, own.rating, edited.trim(), finished);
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
        reviews::submit(identifier, stars.clamp(1, MAX_RATING), &body, finished);
        return None;
    }

    match key {
        "sign-in" => account::sign_in(),
        "write" => write(identifier, changed),
        "delete" => reviews::remove(identifier, finished),
        _ => {}
    }

    None
}
