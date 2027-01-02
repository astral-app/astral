use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::cloud::api::{self, ApiError};
use crate::app::cloud::local;

const RATINGS_PATH: &str = "/v1/addons/ratings?for=marketplace";
const MAX_RATINGS_BYTES: u64 = 512 * 1024;
pub const MAX_RATING: u8 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Rating {
    pub count: u64,
    pub average: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Review {
    pub author_id: String,
    pub author: String,
    #[serde(default)]
    pub image: Option<String>,
    pub rating: u8,
    #[serde(default)]
    pub body: String,
    pub updated_at: i64,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub reply: Option<String>,
    #[serde(default)]
    pub reply_author: Option<String>,
    #[serde(default)]
    pub reply_at: Option<i64>,
}

impl Review {
    /// Whether the author replied before the review became what it is now.
    pub fn changed_after_reply(&self) -> bool {
        self.reply_at
            .is_some_and(|replied| replied < self.updated_at)
    }
}

/// A review others reported or a maintainer hid, as only maintainers see it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ReportedReview {
    pub addon_id: String,
    #[serde(flatten)]
    pub review: Review,
    pub hidden: u8,
    pub reports: u32,
    #[serde(default)]
    pub reasons: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reported {
    #[default]
    Unknown,
    Loading,
    Failed(String),
    Listed(Vec<ReportedReview>),
}

#[derive(Deserialize)]
struct ReportedAnswer {
    reviews: Vec<ReportedReview>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Listing {
    #[serde(default)]
    pub rating: Rating,
    #[serde(default)]
    pub reviews: Vec<Review>,
    #[serde(default)]
    pub moderator: bool,
}

static RATINGS: Mutex<BTreeMap<String, Rating>> = Mutex::new(BTreeMap::new());
static LISTINGS: Mutex<BTreeMap<String, Listing>> = Mutex::new(BTreeMap::new());
static REPORTED: Mutex<Reported> = Mutex::new(Reported::Unknown);

const REPORTED_PATH: &str = "/v1/reviews/reported";
const HIDDEN_BUCKET: &str = "astral::reviews";
const HIDDEN: &str = "hidden";

fn held<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn rating(identifier: &str) -> Option<Rating> {
    held(&RATINGS)
        .get(identifier)
        .copied()
        .filter(|rating| rating.count > 0)
}

const EXPECTED_RATING: f64 = 3.5;
const EXPECTED_VOTES: f64 = 2.0;
const STANDING_STEPS: f64 = 1000.0;

/// Where a rating stands among others. A few votes count less, so one perfect vote stays behind many very good ones.
pub fn standing(rating: Rating) -> u32 {
    let votes = rating.count as f64;
    let expected = EXPECTED_RATING * EXPECTED_VOTES;

    ((rating.average * votes + expected) / (votes + EXPECTED_VOTES) * STANDING_STEPS) as u32
}

pub fn listing(identifier: &str) -> Option<Listing> {
    held(&LISTINGS).get(identifier).cloned()
}

pub fn remember_ratings(fetched: BTreeMap<String, Rating>) {
    *held(&RATINGS) = fetched;
}

pub fn remember_listing(identifier: &str, listing: Listing) {
    held(&RATINGS).insert(identifier.to_owned(), listing.rating);
    held(&LISTINGS).insert(identifier.to_owned(), listing);
}

pub fn summary(rating: Rating) -> String {
    format!("★ {:.1} · {}", rating.average, rating.count)
}

pub fn stars(rating: u8) -> String {
    let filled = usize::from(rating.min(MAX_RATING));

    format!(
        "{}{}",
        "★".repeat(filled),
        "☆".repeat(usize::from(MAX_RATING) - filled)
    )
}

pub fn own_review(listing: &Listing, account: &str) -> Option<Review> {
    listing
        .reviews
        .iter()
        .find(|review| review.author_id == account)
        .cloned()
}

fn path(identifier: &str) -> String {
    format!("/v1/addons/{identifier}/reviews")
}

fn remember_reply(identifier: &str, reply: Result<Value, ApiError>) -> Result<(), String> {
    let listing = reply.map_err(|error| error.message)?;
    let listing = serde_json::from_value::<Listing>(listing)
        .map_err(|error| format!("Failed to read reviews of {identifier}: {error}"))?;
    remember_listing(identifier, listing);
    Ok(())
}

pub fn refresh_ratings(done: impl FnOnce() + Send + 'static) {
    crate::support::executor::spawn(move || {
        let fetched = crate::network::http::fetch_https(
            &format!("{}{RATINGS_PATH}", api::ORIGIN),
            MAX_RATINGS_BYTES,
        )
        .and_then(|body| serde_json::from_slice::<BTreeMap<String, Rating>>(&body).ok());

        if let Some(fetched) = fetched {
            remember_ratings(fetched);
            done();
        }
    });
}

pub fn load(identifier: &str, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    let identifier = identifier.to_owned();
    crate::support::executor::spawn(move || {
        let token = crate::app::cloud::account::token();
        let reply = api::call("GET", &path(&identifier), None, token.as_deref());
        done(remember_reply(&identifier, reply));
    });
}

pub fn submit(
    identifier: &str,
    rating: u8,
    body: &str,
    version: Option<&str>,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    let identifier = identifier.to_owned();
    let review = json!({"rating": rating, "body": body, "version": version});
    crate::support::executor::spawn(move || {
        let reply = api::authenticated("PUT", &path(&identifier), Some(&review));
        done(remember_reply(&identifier, reply));
    });
}

pub fn remove(identifier: &str, done: impl FnOnce(Result<(), String>) + Send + 'static) {
    let identifier = identifier.to_owned();
    crate::support::executor::spawn(move || {
        let reply = api::authenticated("DELETE", &path(&identifier), None);
        done(remember_reply(&identifier, reply));
    });
}

fn send(
    identifier: &str,
    path: String,
    body: Value,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    let identifier = identifier.to_owned();
    crate::support::executor::spawn(move || {
        let reply = api::authenticated("PUT", &path, Some(&body));
        done(remember_reply(&identifier, reply));
    });
}

pub fn report(
    identifier: &str,
    author: &str,
    reason: &str,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    send(
        identifier,
        format!("{}/{author}/report", path(identifier)),
        json!({"reason": reason}),
        done,
    );
}

pub fn reply(
    identifier: &str,
    author: &str,
    body: &str,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    send(
        identifier,
        format!("{}/{author}/reply", path(identifier)),
        json!({"body": body}),
        done,
    );
}

pub fn reported() -> Reported {
    held(&REPORTED).clone()
}

pub fn forget_reported() {
    *held(&REPORTED) = Reported::Unknown;
}

pub fn read_reported(answer: Result<Value, ApiError>) -> Reported {
    let listed = answer.map_err(|error| error.message).and_then(|answer| {
        serde_json::from_value::<ReportedAnswer>(answer)
            .map_err(|error| format!("Failed to read the reported reviews: {error}"))
    });

    match listed {
        Ok(answer) => Reported::Listed(answer.reviews),
        Err(message) => Reported::Failed(message),
    }
}

fn request_reported(
    method: &'static str,
    path: String,
    body: Option<Value>,
    done: impl FnOnce() + Send + 'static,
) {
    *held(&REPORTED) = Reported::Loading;
    crate::support::executor::spawn(move || {
        let answer = read_reported(api::authenticated(method, &path, body.as_ref()));
        *held(&REPORTED) = answer;
        done();
    });
}

pub fn load_reported(done: impl FnOnce() + Send + 'static) {
    request_reported("GET", REPORTED_PATH.to_owned(), None, done);
}

/// Settles a reported review for everyone: hides or shows it and clears its reports.
pub fn settle(identifier: &str, author: &str, hidden: bool, done: impl FnOnce() + Send + 'static) {
    held(&LISTINGS).remove(identifier);
    request_reported(
        "PUT",
        format!("{REPORTED_PATH}/{identifier}/{author}"),
        Some(json!({"hidden": hidden})),
        done,
    );
}

fn hidden_key(identifier: &str, author: &str) -> String {
    format!("{identifier}/{author}")
}

fn hidden_reviews() -> Vec<String> {
    local::get(HIDDEN_BUCKET, HIDDEN)
        .and_then(|hidden| serde_json::from_value(hidden).ok())
        .unwrap_or_default()
}

fn save_hidden(hidden: &[String]) {
    let value = (!hidden.is_empty()).then(|| json!(hidden));
    local::put(HIDDEN_BUCKET, HIDDEN, value);
}

pub fn hidden_here(identifier: &str) -> BTreeSet<String> {
    let prefix = hidden_key(identifier, "");

    hidden_reviews()
        .iter()
        .filter_map(|key| key.strip_prefix(&prefix).map(str::to_owned))
        .collect()
}

pub fn hide_here(identifier: &str, author: &str) {
    let mut hidden = hidden_reviews();
    let key = hidden_key(identifier, author);

    if !hidden.contains(&key) {
        hidden.push(key);
        save_hidden(&hidden);
    }
}

pub fn show_all_here(identifier: &str) {
    let prefix = hidden_key(identifier, "");
    let mut hidden = hidden_reviews();
    hidden.retain(|key| !key.starts_with(&prefix));
    save_hidden(&hidden);
}
