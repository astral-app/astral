use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use worker::{Env, Method, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::api::{cors, error, hex_sha256, now_ms, ok, preflight};
use crate::linked_roles::console_error;
use crate::studio_files::{known_files, missing_files, send_file};

const DATABASE: &str = "INSTALLS";
const KEPT_MS: i64 = 30 * 86_400_000;
const MAX_SHARE_BYTES: usize = 512 << 10;
const MAX_SHARES: u32 = 50;
const ID_LENGTH: usize = 32;
const FILE_KEPT: &str = "public, max-age=3600";

pub const WRITE: &str = "INSERT INTO studio_shares (id, account_id, document, files, created_at, expires_at) \
     SELECT ?1, ?2, ?3, ?4, ?5, ?6 \
     WHERE (SELECT COUNT(*) FROM studio_shares WHERE account_id = ?2 AND expires_at > ?5 AND id <> ?1) < ?7 \
     ON CONFLICT (id) DO UPDATE SET expires_at = excluded.expires_at";

const READ: &str = "SELECT account_id, document, files, expires_at FROM studio_shares \
     WHERE id = ?1 AND expires_at > ?2";

const FORGET_ALL: &str = "DELETE FROM studio_shares WHERE account_id = ?1";
const FORGET_EXPIRED: &str = "DELETE FROM studio_shares WHERE expires_at <= ?1";

/// An addon someone shares with a link, and the files it needs.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Share {
    pub document: Map<String, Value>,
    pub files: Vec<String>,
}

/// Where a shared addon is found, and until when.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Shared {
    pub id: String,
    pub expires_at: i64,
}

/// A shared addon as its link opens it.
#[derive(Debug, PartialEq, Serialize)]
pub struct SharedAddon {
    pub document: Map<String, Value>,
    pub expires_at: i64,
}

#[derive(Deserialize)]
struct Row {
    account_id: String,
    document: String,
    files: String,
    expires_at: f64,
}

/// Reads what to share, or nothing when it is too big or lists something that is no file.
pub fn read_share(body: &[u8]) -> Option<Share> {
    if body.len() > MAX_SHARE_BYTES {
        return None;
    }

    let share = serde_json::from_slice::<Share>(body).ok()?;

    Some(Share {
        files: known_files(share.files)?,
        document: share.document,
    })
}

/// Names a share after who shares it and all it holds, so sharing it again renews the same link.
pub fn share_id(account: &str, document: &str, files: &str) -> String {
    hex_sha256(&format!("{account}\n{files}\n{document}"))[..ID_LENGTH].to_owned()
}

async fn share(mut request: Request, context: &RouteContext<()>) -> Result<Response> {
    let env = &context.env;

    let Some(account) = caller(env, &request).await? else {
        return signed_out();
    };

    let Some(share) = read_share(&request.bytes().await?) else {
        return error(
            "invalid_request",
            "The addon is too big to share, or isn't one.",
            400,
        );
    };

    let database = env.d1(DATABASE)?;
    let files = serde_json::to_string(&share.files)?;

    if !missing_files(&database, &account.id, share.files)
        .await?
        .is_empty()
    {
        return error("files_missing", "Some of its files aren't stored yet.", 409);
    }

    let document = serde_json::to_string(&share.document)?;
    let id = share_id(&account.id, &document, &files);
    let now = now_ms();
    let expires_at = now + KEPT_MS;
    let written = database
        .prepare(WRITE)
        .bind(&[
            id.as_str().into(),
            account.id.as_str().into(),
            document.into(),
            files.into(),
            (now as f64).into(),
            (expires_at as f64).into(),
            MAX_SHARES.into(),
        ])?
        .run()
        .await?
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or(0);

    if written == 0 {
        return error(
            "too_many_shares",
            "You share 50 packs already. Each link ends after 30 days.",
            429,
        );
    }

    ok(&Shared { id, expires_at })
}

async fn read(env: &Env, id: &str) -> Result<Option<Row>> {
    env.d1(DATABASE)?
        .prepare(READ)
        .bind(&[id.into(), (now_ms() as f64).into()])?
        .first::<Row>(None)
        .await
}

fn lists(files: &str, hash: &str) -> bool {
    serde_json::from_str::<Vec<String>>(files)
        .is_ok_and(|files| files.iter().any(|file| file == hash))
}

async fn open(context: &RouteContext<()>) -> Result<Response> {
    let gone = || error("not_found", "This link has ended.", 404);

    let Some(id) = context.param("id") else {
        return gone();
    };

    let Some(row) = read(&context.env, id).await? else {
        return gone();
    };

    match context.param("hash") {
        Some(hash) if lists(&row.files, hash) => {
            send_file(&context.env, &row.account_id, hash, FILE_KEPT).await
        }
        Some(_) => gone(),
        None => ok(&SharedAddon {
            document: serde_json::from_str(&row.document)?,
            expires_at: row.expires_at as i64,
        }),
    }
}

/// Ends every share link of an account.
pub async fn forget_all(env: &Env, account: &str) -> Result<()> {
    env.d1(DATABASE)?
        .prepare(FORGET_ALL)
        .bind(&[account.into()])?
        .run()
        .await?;

    Ok(())
}

pub async fn forget_expired(env: &Env) {
    let forgotten = async {
        env.d1(DATABASE)?
            .prepare(FORGET_EXPIRED)
            .bind(&[(now_ms() as f64).into()])?
            .run()
            .await
    };

    if let Err(failure) = forgotten.await {
        console_error(&format!("Failed to forget ended share links: {failure}"));
    }
}

async fn respond(request: Request, context: &RouteContext<()>) -> Result<Response> {
    match (request.method(), context.param("id")) {
        (Method::Post, None) => share(request, context).await,
        (Method::Get, Some(_)) => open(context).await,
        (_, None) => error("method_not_allowed", "Use POST.", 405),
        _ => error("method_not_allowed", "Use GET.", 405),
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
        .on_async("/v1/studio/shares", handle)
        .on_async("/v1/studio/shares/:id", handle)
        .on_async("/v1/studio/shares/:id/files/:hash", handle)
}
