use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::cloud::api::{self, ApiError};

const RATINGS_PATH: &str = "/v1/addons/ratings";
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
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Listing {
    #[serde(default)]
    pub rating: Rating,
    #[serde(default)]
    pub reviews: Vec<Review>,
}

static RATINGS: Mutex<BTreeMap<String, Rating>> = Mutex::new(BTreeMap::new());
static LISTINGS: Mutex<BTreeMap<String, Listing>> = Mutex::new(BTreeMap::new());

fn held<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn rating(identifier: &str) -> Option<Rating> {
    held(&RATINGS)
        .get(identifier)
        .copied()
        .filter(|rating| rating.count > 0)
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
        let reply = api::call("GET", &path(&identifier), None, None);
        done(remember_reply(&identifier, reply));
    });
}

pub fn submit(
    identifier: &str,
    rating: u8,
    body: &str,
    done: impl FnOnce(Result<(), String>) + Send + 'static,
) {
    let identifier = identifier.to_owned();
    let review = json!({"rating": rating, "body": body});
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
