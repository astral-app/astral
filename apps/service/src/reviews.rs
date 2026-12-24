use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, Method, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::api::{self, error, now_ms};
use crate::installs::is_addon_id;
use crate::moderation::is_moderator;

pub const DATABASE: &str = "INSTALLS";
const MIN_RATING: u8 = 1;
const MAX_RATING: u8 = 5;
const MAX_BODY_CHARACTERS: usize = 1000;
const MAX_VERSION_LENGTH: usize = 32;
pub const MAX_REQUEST_BYTES: usize = 16 * 1024;
const LISTED_REVIEWS: f64 = 50.0;
const RATINGS_CACHE_SECONDS: u64 = 300;

const READ_RATINGS: &str = "SELECT addon_id, COUNT(*) AS count, AVG(rating) AS average FROM reviews WHERE hidden = 0 GROUP BY addon_id";

const READ_RATING: &str = "SELECT addon_id, COUNT(*) AS count, AVG(rating) AS average FROM reviews WHERE addon_id = ?1 AND hidden = 0";

const READ_REVIEWS: &str = "SELECT accounts.id AS author_id, accounts.name AS author, accounts.image AS image, reviews.rating AS rating, reviews.body AS body, reviews.updated_at AS updated_at, \
     reviews.version AS version, reviews.reply AS reply, reviews.reply_author AS reply_author, reviews.reply_at AS reply_at \
     FROM reviews JOIN accounts ON accounts.id = reviews.account_id WHERE reviews.addon_id = ?1 AND reviews.hidden = 0 ORDER BY reviews.updated_at DESC LIMIT ?2";

const WRITE_REVIEW: &str = "INSERT INTO reviews (addon_id, account_id, rating, body, updated_at, version) VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
     ON CONFLICT (addon_id, account_id) DO UPDATE SET rating = excluded.rating, body = excluded.body, updated_at = excluded.updated_at, version = excluded.version";

const DELETE_REVIEW: &str =
    "DELETE FROM reviews WHERE addon_id = ?1 AND account_id = ?2 AND hidden = 0";

const BLANK_HIDDEN_REVIEW: &str =
    "UPDATE reviews SET body = '' WHERE addon_id = ?1 AND account_id = ?2 AND hidden = 1";

const IS_HIDDEN: &str =
    "SELECT hidden FROM reviews WHERE addon_id = ?1 AND account_id = ?2 AND hidden = 1";

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Submission {
    pub rating: u8,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Rating {
    pub count: u64,
    pub average: f64,
}

#[derive(Deserialize)]
struct RatingRow {
    addon_id: Option<String>,
    count: u64,
    average: Option<f64>,
}

#[derive(Serialize, Deserialize)]
struct ReviewRow {
    author_id: String,
    author: String,
    image: Option<String>,
    rating: u8,
    body: String,
    updated_at: i64,
    version: Option<String>,
    reply: Option<String>,
    reply_author: Option<String>,
    reply_at: Option<i64>,
}

pub fn submission(bytes: &[u8]) -> std::result::Result<Submission, &'static str> {
    let submission: Submission = serde_json::from_slice(bytes).map_err(|_| "Not a review.")?;

    if !(MIN_RATING..=MAX_RATING).contains(&submission.rating) {
        return Err("A rating is 1 to 5 stars.");
    }

    let body = submission.body.trim().to_owned();

    if body.chars().count() > MAX_BODY_CHARACTERS {
        return Err("A review is at most 1000 characters.");
    }

    Ok(Submission {
        rating: submission.rating,
        body,
        version: submission.version.filter(|version| is_version(version)),
    })
}

fn is_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= MAX_VERSION_LENGTH
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+' | b'~'))
}

pub fn rounded(average: f64) -> f64 {
    (average * 10.0).round() / 10.0
}

fn rating_of(row: &RatingRow) -> Rating {
    Rating {
        count: row.count,
        average: rounded(row.average.unwrap_or(0.0)),
    }
}

async fn ratings(_request: Request, context: RouteContext<()>) -> Result<Response> {
    crate::edge_cache::shared("ratings", async || read_ratings(&context).await).await
}

async fn read_ratings(context: &RouteContext<()>) -> Result<Response> {
    let rows = context
        .d1(DATABASE)?
        .prepare(READ_RATINGS)
        .all()
        .await?
        .results::<RatingRow>()?;
    let ratings: BTreeMap<String, Rating> = rows
        .iter()
        .filter_map(|row| Some((row.addon_id.clone()?, rating_of(row))))
        .collect();
    let mut response = Response::from_json(&ratings)?;
    response.headers_mut().set(
        "cache-control",
        &format!("public, max-age={RATINGS_CACHE_SECONDS}"),
    )?;

    api::public(response)
}

pub async fn listing(database: &D1Database, id: &str, moderator: bool) -> Result<Response> {
    let rating = database
        .prepare(READ_RATING)
        .bind(&[id.into()])?
        .first::<RatingRow>(None)
        .await?
        .map(|row| rating_of(&row))
        .unwrap_or(Rating {
            count: 0,
            average: 0.0,
        });
    let reviews = database
        .prepare(READ_REVIEWS)
        .bind(&[id.into(), LISTED_REVIEWS.into()])?
        .all()
        .await?
        .results::<ReviewRow>()?;

    api::ok(&json!({ "rating": rating, "reviews": reviews, "moderator": moderator }))
}

async fn is_hidden(database: &D1Database, addon: &str, account: &str) -> Result<bool> {
    let found = database
        .prepare(IS_HIDDEN)
        .bind(&[addon.into(), account.into()])?
        .first::<u8>(Some("hidden"))
        .await?;

    Ok(found.is_some())
}

async fn reviews(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(id) = context.param("id").filter(|id| is_addon_id(id)).cloned() else {
        return error("invalid_addon", "Not an addon id.", 400);
    };

    let database = context.d1(DATABASE)?;

    let account = caller(&context.env, &request).await?;

    if request.method() == Method::Get {
        let moderator = account.is_some_and(|account| is_moderator(&account.id));
        return api::public(listing(&database, &id, moderator).await?);
    }

    let Some(account) = account else {
        return signed_out();
    };

    match request.method() {
        Method::Put => {
            let body = request.bytes().await?;

            if body.len() > MAX_REQUEST_BYTES {
                return error("review_too_large", "The review is too large.", 413);
            }

            let review = match submission(&body) {
                Ok(review) => review,
                Err(message) => return error("invalid_review", message, 400),
            };

            if is_hidden(&database, &id, &account.id).await? {
                return error(
                    "review_hidden",
                    "astral's maintainers hid your review of this addon.",
                    403,
                );
            }

            database
                .prepare(WRITE_REVIEW)
                .bind(&[
                    id.as_str().into(),
                    account.id.as_str().into(),
                    f64::from(review.rating).into(),
                    review.body.as_str().into(),
                    (now_ms() as f64).into(),
                    review.version.as_deref().into(),
                ])?
                .run()
                .await?;
        }
        Method::Delete => {
            let own = [id.as_str().into(), account.id.as_str().into()];
            database
                .batch(vec![
                    database.prepare(DELETE_REVIEW).bind(&own)?,
                    database.prepare(BLANK_HIDDEN_REVIEW).bind(&own)?,
                ])
                .await?;
        }
        _ => return error("method_not_allowed", "Use GET, PUT or DELETE.", 405),
    }

    listing(&database, &id, is_moderator(&account.id)).await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/addons/ratings", ratings)
        .on_async("/v1/addons/:id/reviews", reviews)
}
