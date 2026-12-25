use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use worker::{D1Database, Env, Method, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::addon_pictures::digest;
use crate::api::{cors, error, now_ms, ok, preflight};
use crate::linked_roles::console_error;

const DATABASE: &str = "INSTALLS";
const BUCKET: &str = "STUDIO_FILES";
const ROUTE: &str = "/v1/studio/files";
const FILE_LIMIT: usize = 16 << 20;
const ACCOUNT_LIMIT: u64 = 100 << 20;
const ACCOUNT_FILES: u32 = 2000;
const LIST_LIMIT: usize = 1000;
const UNUSED_KEPT_MS: i64 = 2 * 86_400_000;
const DELETED_AT_ONCE: usize = 1000;
const OWN_KEPT: &str = "private, max-age=31536000, immutable";

pub const RECORD: &str = "INSERT INTO studio_files (account_id, hash, size, used_at) SELECT ?1, ?2, ?3, ?4 \
     WHERE (SELECT COALESCE(SUM(size), 0) FROM studio_files WHERE account_id = ?1 AND hash <> ?2) + ?3 <= ?5 \
     AND (SELECT COUNT(*) FROM studio_files WHERE account_id = ?1 AND hash <> ?2) < ?6 \
     ON CONFLICT (account_id, hash) DO UPDATE SET used_at = excluded.used_at";

pub const TOUCH: &str = "UPDATE studio_files SET used_at = ?3 \
     WHERE account_id = ?1 AND hash IN (SELECT value FROM json_each(?2)) RETURNING hash";

const READ_USED: &str =
    "SELECT COALESCE(SUM(size), 0) AS used FROM studio_files WHERE account_id = ?1";

const LIST_ALL: &str = "SELECT hash FROM studio_files WHERE account_id = ?1";
const FORGET_ALL: &str = "DELETE FROM studio_files WHERE account_id = ?1";

pub const OLDEST: &str =
    "SELECT account_id FROM studio_files WHERE used_at < ?1 ORDER BY used_at LIMIT 1";

pub const FORGET_UNUSED: &str = "DELETE FROM studio_files WHERE account_id = ?1 AND used_at < ?2 \
     AND NOT EXISTS (SELECT 1 FROM playground_workspaces WHERE account_id = ?1 AND instr(state, studio_files.hash) > 0) \
     AND NOT EXISTS (SELECT 1 FROM studio_shares WHERE account_id = ?1 AND expires_at > ?3 \
     AND instr(files, studio_files.hash) > 0) RETURNING hash";

const KEEP_REST: &str =
    "UPDATE studio_files SET used_at = ?3 WHERE account_id = ?1 AND used_at < ?2";

/// Pack files of the studio, named by the SHA-256 of what they hold.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileList {
    pub files: Vec<String>,
}

/// Which files the account doesn't hold yet, and how many bytes of its room are taken.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Missing {
    pub missing: Vec<String>,
    pub used: u64,
    pub limit: u64,
}

pub fn file_key(account: &str, hash: &str) -> String {
    format!("files/{account}/{hash}")
}

/// Reads a list of files, or nothing when it is too long or names something else.
pub fn read_list(body: &[u8]) -> Option<Vec<String>> {
    let list = serde_json::from_slice::<FileList>(body).ok()?;

    known_files(list.files)
}

/// The files without repeats, or nothing when there are too many or one is no SHA-256.
pub fn known_files(files: Vec<String>) -> Option<Vec<String>> {
    if files.len() > LIST_LIMIT || files.iter().any(|hash| digest(hash).is_none()) {
        return None;
    }

    Some(
        files
            .into_iter()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    )
}

/// The asked files the account doesn't hold.
pub fn absent(asked: Vec<String>, held: &[String]) -> Vec<String> {
    asked
        .into_iter()
        .filter(|hash| !held.contains(hash))
        .collect()
}

#[derive(Deserialize)]
struct Held {
    hash: String,
}

fn hashes(rows: Vec<Held>) -> Vec<String> {
    rows.into_iter().map(|row| row.hash).collect()
}

/// Marks the account's files as in use, and answers with those it doesn't hold.
pub async fn missing_files(
    database: &D1Database,
    account: &str,
    asked: Vec<String>,
) -> Result<Vec<String>> {
    let held = database
        .prepare(TOUCH)
        .bind(&[
            account.into(),
            serde_json::to_string(&asked)?.into(),
            (now_ms() as f64).into(),
        ])?
        .all()
        .await?
        .results::<Held>()?;

    Ok(absent(asked, &hashes(held)))
}

async fn used(database: &D1Database, account: &str) -> Result<u64> {
    Ok(database
        .prepare(READ_USED)
        .bind(&[account.into()])?
        .first::<u64>(Some("used"))
        .await?
        .unwrap_or(0))
}

async fn find_missing(mut request: Request, env: &Env, account: &str) -> Result<Response> {
    let Some(asked) = read_list(&request.bytes().await?) else {
        return error("invalid_request", "Not a list of files.", 400);
    };

    forget_unused(env, account).await?;

    let database = env.d1(DATABASE)?;

    ok(&Missing {
        missing: missing_files(&database, account, asked).await?,
        used: used(&database, account).await?,
        limit: ACCOUNT_LIMIT,
    })
}

fn too_large(size: usize) -> bool {
    size == 0 || size > FILE_LIMIT
}

fn announced_size(request: &Request) -> Result<Option<usize>> {
    Ok(request
        .headers()
        .get("content-length")?
        .and_then(|length| length.parse().ok()))
}

async fn store(mut request: Request, env: &Env, account: &str, hash: &str) -> Result<Response> {
    let refused = || error("file_too_large", "The file is empty or over 16 MB.", 413);

    if announced_size(&request)?.is_some_and(too_large) {
        return refused();
    }

    let bytes = request.bytes().await?;
    let size = bytes.len();

    if too_large(size) {
        return refused();
    }

    let bucket = env.bucket(BUCKET)?;
    let key = file_key(account, hash);
    let kept = bucket
        .put(&key, bytes)
        .sha256(digest(hash).unwrap_or_default())
        .execute()
        .await;

    if let Err(failure) = kept {
        console_error(&format!(
            "Failed to store the studio file {hash}: {failure}"
        ));

        return error("damaged", "The file did not arrive whole.", 400);
    }

    let recorded = env
        .d1(DATABASE)?
        .prepare(RECORD)
        .bind(&[
            account.into(),
            hash.into(),
            (size as f64).into(),
            (now_ms() as f64).into(),
            (ACCOUNT_LIMIT as f64).into(),
            ACCOUNT_FILES.into(),
        ])?
        .run()
        .await?
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or(0);

    if recorded == 0 {
        bucket.delete(key).await?;

        return error(
            "storage_full",
            "Your packs take more than the 100 MB an account holds.",
            413,
        );
    }

    ok(&FileList {
        files: vec![hash.to_owned()],
    })
}

/// Answers with a stored file as bytes a browser never shows or runs.
pub async fn send_file(env: &Env, account: &str, hash: &str, kept: &str) -> Result<Response> {
    let missing = || error("not_found", "This file is gone.", 404);

    let Some(object) = env
        .bucket(BUCKET)?
        .get(file_key(account, hash))
        .execute()
        .await?
    else {
        return missing();
    };

    let Some(body) = object.body() else {
        return missing();
    };

    let mut answer = Response::from_body(body.response_body()?)?;
    let headers = answer.headers_mut();
    headers.set("content-type", "application/octet-stream")?;
    headers.set("content-disposition", "attachment")?;
    headers.set("x-content-type-options", "nosniff")?;
    headers.set("cache-control", kept)?;

    Ok(answer)
}

async fn delete_objects(env: &Env, account: &str, files: &[String]) -> Result<()> {
    let bucket = env.bucket(BUCKET)?;

    for some in files.chunks(DELETED_AT_ONCE) {
        let keys: Vec<String> = some.iter().map(|hash| file_key(account, hash)).collect();

        bucket.delete_multiple(keys).await?;
    }

    Ok(())
}

/// Deletes the account's files that neither its workspace nor a live share link lists.
async fn forget_unused(env: &Env, account: &str) -> Result<()> {
    let now = now_ms();
    let before = (now - UNUSED_KEPT_MS) as f64;
    let forgotten = env
        .d1(DATABASE)?
        .prepare(FORGET_UNUSED)
        .bind(&[account.into(), before.into(), (now as f64).into()])?
        .all()
        .await?
        .results::<Held>()?;

    delete_objects(env, account, &hashes(forgotten)).await
}

/// Deletes every file of an account.
pub async fn forget_all(env: &Env, account: &str) -> Result<()> {
    let database = env.d1(DATABASE)?;
    let files = database
        .prepare(LIST_ALL)
        .bind(&[account.into()])?
        .all()
        .await?
        .results::<Held>()?;

    delete_objects(env, account, &hashes(files)).await?;
    database
        .prepare(FORGET_ALL)
        .bind(&[account.into()])?
        .run()
        .await?;

    Ok(())
}

async fn clean_one(env: &Env) -> Result<()> {
    let now = now_ms();
    let before = (now - UNUSED_KEPT_MS) as f64;
    let database = env.d1(DATABASE)?;
    let oldest = database
        .prepare(OLDEST)
        .bind(&[before.into()])?
        .first::<String>(Some("account_id"))
        .await?;

    let Some(account) = oldest else {
        return Ok(());
    };

    forget_unused(env, &account).await?;
    database
        .prepare(KEEP_REST)
        .bind(&[account.as_str().into(), before.into(), (now as f64).into()])?
        .run()
        .await?;

    Ok(())
}

/// Cleans up the account whose files were looked at longest ago.
pub async fn clean(env: &Env) {
    if let Err(failure) = clean_one(env).await {
        console_error(&format!("Failed to forget unused studio files: {failure}"));
    }
}

async fn respond(request: Request, context: &RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let env = &context.env;

    let Some(hash) = context.param("hash") else {
        return match request.method() {
            Method::Post => find_missing(request, env, &account.id).await,
            _ => error("method_not_allowed", "Use POST.", 405),
        };
    };

    if digest(hash).is_none() {
        return error("invalid_request", "Name the file by its SHA-256.", 400);
    }

    match request.method() {
        Method::Get => send_file(env, &account.id, hash, OWN_KEPT).await,
        Method::Put => store(request, env, &account.id, hash).await,
        _ => error("method_not_allowed", "Use GET or PUT.", 405),
    }
}

async fn handle(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = respond(request.clone()?, &context).await?;

    cors(&request, response)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .on_async(ROUTE, handle)
        .on_async("/v1/studio/files/:hash", handle)
}
