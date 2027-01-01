use astral_sync_format::{EarlierCopies, EarlierCopy, Put};
use serde::Deserialize;
use worker::{
    D1Database, D1PreparedStatement, Method, Request, Response, Result, RouteContext, Router,
};

use crate::account::{caller, signed_out};
use crate::api::{self, error, now_ms};
use crate::sync::{StoredRow, state_of};

const DATABASE: &str = "INSTALLS";
const PATH: &str = "/v1/sync/copies";

/// How long a copy stays the newest one, so a day of changes uses up one of them.
pub const COPY_INTERVAL_MS: i64 = 20 * 60 * 60 * 1000;
pub const MAX_COPIES: u32 = 5;

/// Copies what `?2` is about to replace: once a day, when less than half of it is left, or when the phone asks.
pub const KEEP_COPY: &str = "INSERT OR IGNORE INTO sync_copies (account_id, revision, document, updated_at, copied_at) \
     SELECT account_id, revision, document, updated_at, ?3 FROM sync_documents \
     WHERE account_id = ?1 AND revision = ?2 \
     AND (?5 OR document NOT LIKE '{\"sealed\":%') \
     AND (?7 OR length(document) > 2 * ?4 \
     OR NOT EXISTS (SELECT 1 FROM sync_copies WHERE account_id = ?1 AND copied_at > ?6))";

/// Keeps the newest copies, and only those that are locked or readable like the data is now.
pub const DROP_COPIES: &str = "DELETE FROM sync_copies WHERE account_id = ?1 AND (revision NOT IN \
     (SELECT revision FROM sync_copies WHERE account_id = ?1 ORDER BY revision DESC LIMIT ?2) \
     OR (document LIKE '{\"sealed\":%') <> (SELECT document LIKE '{\"sealed\":%' FROM sync_documents WHERE account_id = ?1))";

pub const DROP_ALL: &str = "DELETE FROM sync_copies WHERE account_id = ?1";

const LIST: &str = "SELECT revision, updated_at, length(document) AS bytes FROM sync_copies \
     WHERE account_id = ?1 ORDER BY revision DESC";

const READ: &str = "SELECT revision, document, updated_at FROM sync_copies WHERE account_id = ?1 AND revision = ?2";

#[derive(Deserialize)]
struct Row {
    revision: f64,
    updated_at: f64,
    bytes: f64,
}

fn number(value: u64) -> worker::wasm_bindgen::JsValue {
    (value as f64).into()
}

/// The steps before and after data is saved, to run with it as one change.
pub fn around(
    database: &D1Database,
    account: &str,
    put: &Put,
    text: &str,
    may_open: bool,
    save: D1PreparedStatement,
) -> Result<Vec<D1PreparedStatement>> {
    let now = now_ms();

    Ok(vec![
        database.prepare(KEEP_COPY).bind(&[
            account.into(),
            number(put.revision),
            (now as f64).into(),
            number(text.chars().count() as u64),
            f64::from(u8::from(may_open)).into(),
            ((now - COPY_INTERVAL_MS) as f64).into(),
            f64::from(u8::from(put.keep_copy)).into(),
        ])?,
        save,
        database
            .prepare(DROP_COPIES)
            .bind(&[account.into(), MAX_COPIES.into()])?,
    ])
}

async fn list(database: &D1Database, account: &str) -> Result<Response> {
    let rows = database
        .prepare(LIST)
        .bind(&[account.into()])?
        .all()
        .await?
        .results::<Row>()?;
    let copies = rows
        .into_iter()
        .map(|row| EarlierCopy {
            revision: row.revision as u64,
            updated_at: row.updated_at as i64,
            bytes: row.bytes as u64,
        })
        .collect();

    api::ok(&EarlierCopies { copies })
}

async fn read(database: &D1Database, account: &str, revision: u64) -> Result<Response> {
    let row = database
        .prepare(READ)
        .bind(&[account.into(), number(revision)])?
        .first::<StoredRow>(None)
        .await?;

    match row {
        Some(row) => api::ok(&state_of(row)?),
        None => gone(),
    }
}

fn gone() -> Result<Response> {
    error("not_found", "That copy is gone.", 404)
}

async fn handle(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let database = context.d1(DATABASE)?;
    let revision = context.param("revision").map(|text| text.parse::<u64>());

    match (request.method(), revision) {
        (Method::Get, None) => list(&database, &account.id).await,
        (Method::Get, Some(Ok(revision))) => read(&database, &account.id, revision).await,
        (Method::Get, Some(Err(_))) => gone(),
        _ => error("method_not_allowed", "Use GET.", 405),
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .on_async(PATH, handle)
        .on_async("/v1/sync/copies/:revision", handle)
}
