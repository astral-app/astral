use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Fetch, Method, Request, Response, Result, RouteContext, Router, Url};

use crate::account::{Account, caller, signed_out};
use crate::api::{self, error, now_ms};
use crate::installs::is_addon_id;
use crate::reviews::{DATABASE, MAX_REQUEST_BYTES, listing};

const MODERATORS: [&str; 1] = ["224617799434108928"];
const CATALOG: &str = "https://astral.llc/catalog/index.toml";
const MAX_REPLY_CHARACTERS: usize = 1000;

const WRITE_REPORT: &str = "INSERT INTO review_reports (addon_id, account_id, reporter_id, reason, reported_at) \
     SELECT addon_id, account_id, ?3, ?4, ?5 FROM reviews WHERE addon_id = ?1 AND account_id = ?2 AND hidden = 0 \
     ON CONFLICT (addon_id, account_id, reporter_id) DO UPDATE SET reason = excluded.reason, reported_at = excluded.reported_at";

const WRITE_REPLY: &str = "UPDATE reviews SET reply = ?3, reply_author = ?4, reply_at = ?5 \
     WHERE addon_id = ?1 AND account_id = ?2 AND hidden = 0";

const READ_REPORTED: &str = "SELECT reviews.addon_id AS addon_id, reviews.account_id AS author_id, accounts.name AS author, accounts.image AS image, \
     reviews.rating AS rating, reviews.body AS body, reviews.updated_at AS updated_at, reviews.version AS version, reviews.hidden AS hidden, \
     COUNT(review_reports.reporter_id) AS reports, GROUP_CONCAT(DISTINCT review_reports.reason) AS reasons \
     FROM reviews JOIN accounts ON accounts.id = reviews.account_id \
     LEFT JOIN review_reports ON review_reports.addon_id = reviews.addon_id AND review_reports.account_id = reviews.account_id \
     GROUP BY reviews.addon_id, reviews.account_id HAVING reports > 0 OR reviews.hidden = 1 \
     ORDER BY reports DESC, reviews.updated_at DESC LIMIT 100";

const SET_HIDDEN: &str = "UPDATE reviews SET hidden = ?3 WHERE addon_id = ?1 AND account_id = ?2";
const CLEAR_REPORTS: &str = "DELETE FROM review_reports WHERE addon_id = ?1 AND account_id = ?2";

/// Why someone reports a review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Spam,
    Abuse,
    OffTopic,
}

impl Reason {
    fn name(self) -> &'static str {
        match self {
            Self::Spam => "spam",
            Self::Abuse => "abuse",
            Self::OffTopic => "off_topic",
        }
    }
}

#[derive(Deserialize)]
struct Report {
    reason: Reason,
}

#[derive(Deserialize)]
struct Reply {
    body: String,
}

#[derive(Deserialize)]
struct Verdict {
    hidden: bool,
}

#[derive(Serialize, Deserialize)]
struct ReportedReview {
    addon_id: String,
    author_id: String,
    author: String,
    image: Option<String>,
    rating: u8,
    body: String,
    updated_at: i64,
    version: Option<String>,
    hidden: u8,
    reports: u32,
    reasons: Option<String>,
}

#[derive(Deserialize)]
struct CatalogAddon {
    id: String,
    #[serde(default)]
    authors: Vec<CatalogAuthor>,
}

#[derive(Deserialize)]
struct CatalogAuthor {
    #[serde(default)]
    id: String,
}

pub fn is_moderator(account: &str) -> bool {
    MODERATORS.contains(&account)
}

/// Whether the published catalog names the account as an author of the addon, of any kind.
pub fn is_author(catalog: &str, addon: &str, account: &str) -> bool {
    let Ok(sections) = toml::from_str::<BTreeMap<String, toml::Value>>(catalog) else {
        return false;
    };

    sections
        .into_values()
        .filter_map(|section| section.try_into::<Vec<CatalogAddon>>().ok())
        .flatten()
        .filter(|entry| entry.id == addon)
        .flat_map(|entry| entry.authors)
        .any(|author| author.id == account)
}

pub fn reply_text(body: &str) -> std::result::Result<Option<String>, &'static str> {
    let body = body.trim();

    if body.chars().count() > MAX_REPLY_CHARACTERS {
        return Err("A reply is at most 1000 characters.");
    }

    Ok((!body.is_empty()).then(|| body.to_owned()))
}

fn is_account_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|byte| byte.is_ascii_digit())
}

struct Target {
    addon: String,
    author: String,
}

impl Target {
    fn of(context: &RouteContext<()>) -> Option<Self> {
        Some(Self {
            addon: context.param("id").filter(|id| is_addon_id(id)).cloned()?,
            author: context
                .param("author")
                .filter(|id| is_account_id(id))
                .cloned()?,
        })
    }

    fn binds<const COUNT: usize>(&self, rest: [JsValue; COUNT]) -> Vec<JsValue> {
        [self.addon.as_str().into(), self.author.as_str().into()]
            .into_iter()
            .chain(rest)
            .collect()
    }
}

async fn body<T: serde::de::DeserializeOwned>(request: &mut Request) -> Result<Option<T>> {
    let bytes = request.bytes().await?;

    if bytes.len() > MAX_REQUEST_BYTES {
        return Ok(None);
    }

    Ok(serde_json::from_slice(&bytes).ok())
}

fn unknown_review() -> Result<Response> {
    error("unknown_review", "There is no such review.", 404)
}

async fn wrote(database: &D1Database, statement: &str, values: &[JsValue]) -> Result<bool> {
    let result = database.prepare(statement).bind(values)?.run().await?;

    Ok(result
        .meta()?
        .and_then(|meta| meta.changes)
        .is_some_and(|changes| changes > 0))
}

async fn report(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(target) = Target::of(&context) else {
        return unknown_review();
    };

    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    if account.id == target.author {
        return error("own_review", "You can't report your own review.", 400);
    }

    let Some(report) = body::<Report>(&mut request).await? else {
        return error("invalid_report", "Not a report.", 400);
    };

    let database = context.d1(DATABASE)?;
    let values = target.binds([
        account.id.as_str().into(),
        report.reason.name().into(),
        (now_ms() as f64).into(),
    ]);

    if !wrote(&database, WRITE_REPORT, &values).await? {
        return unknown_review();
    }

    listing(&database, &target.addon, is_moderator(&account.id)).await
}

async fn catalog() -> Result<String> {
    let mut response = Fetch::Url(Url::parse(CATALOG)?).send().await?;

    if response.status_code() != 200 {
        return Err(worker::Error::RustError(format!(
            "the catalog answered {}",
            response.status_code()
        )));
    }

    response.text().await
}

async fn write_reply(
    database: &D1Database,
    target: &Target,
    account: &Account,
    text: Option<String>,
) -> Result<bool> {
    let (author, at) = match &text {
        Some(_) => (account.name.as_str().into(), (now_ms() as f64).into()),
        None => (JsValue::NULL, JsValue::NULL),
    };

    wrote(
        database,
        WRITE_REPLY,
        &target.binds([text.as_deref().into(), author, at]),
    )
    .await
}

async fn reply(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(target) = Target::of(&context) else {
        return unknown_review();
    };

    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let Some(reply) = body::<Reply>(&mut request).await? else {
        return error("invalid_reply", "Not a reply.", 400);
    };

    let text = match reply_text(&reply.body) {
        Ok(text) => text,
        Err(message) => return error("invalid_reply", message, 400),
    };

    let Ok(catalog) = catalog().await else {
        return error(
            "catalog_unavailable",
            "Couldn't check who wrote this addon. Try again later.",
            503,
        );
    };

    if !is_author(&catalog, &target.addon, &account.id) {
        return error(
            "not_the_author",
            "Only the addon's authors can reply to its reviews.",
            403,
        );
    }

    let database = context.d1(DATABASE)?;

    if !write_reply(&database, &target, &account, text).await? {
        return unknown_review();
    }

    listing(&database, &target.addon, is_moderator(&account.id)).await
}

async fn reported_list(database: &D1Database) -> Result<Response> {
    let reviews = database
        .prepare(READ_REPORTED)
        .all()
        .await?
        .results::<ReportedReview>()?;

    api::ok(&json!({ "reviews": reviews }))
}

async fn reported(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    if !is_moderator(&account.id) {
        return error("forbidden", "Only astral's maintainers can do this.", 403);
    }

    let database = context.d1(DATABASE)?;

    if request.method() == Method::Get {
        return reported_list(&database).await;
    }

    let Some(target) = Target::of(&context) else {
        return unknown_review();
    };

    let Some(verdict) = body::<Verdict>(&mut request).await? else {
        return error("invalid_verdict", "Not a decision.", 400);
    };

    database
        .batch(vec![
            database
                .prepare(SET_HIDDEN)
                .bind(&target.binds([u32::from(verdict.hidden).into()]))?,
            database.prepare(CLEAR_REPORTS).bind(&target.binds([]))?,
        ])
        .await?;

    reported_list(&database).await
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .put_async("/v1/addons/:id/reviews/:author/report", report)
        .put_async("/v1/addons/:id/reviews/:author/reply", reply)
        .get_async("/v1/reviews/reported", reported)
        .put_async("/v1/reviews/reported/:id/:author", reported)
}
