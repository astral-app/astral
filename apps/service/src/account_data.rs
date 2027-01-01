use serde_json::{Value, json};

use worker::{
    D1Database, Env, Method, Request, Response, Result, RouteContext, Router, kv::KvStore,
};

use crate::account::{Account, SessionEntry, StoredSession, caller, session_entry, signed_out};
use crate::api::{self, bearer_token, error, hex_sha256, now_ms};
use crate::studio_files;

const DATABASE: &str = "INSTALLS";
const LINKS: &str = "LINKS";

const READ_ACCOUNT: &str =
    "SELECT id, name, image, created_at, updated_at FROM accounts WHERE id = ?1";

const READ_DEVICES: &str = "SELECT token_hash, device, created_at, used_at FROM sessions WHERE account_id = ?1 ORDER BY used_at DESC";

const READ_SYNC: &str =
    "SELECT revision, document, updated_at FROM sync_documents WHERE account_id = ?1";

const READ_SYNC_COPIES: &str = "SELECT revision, document, updated_at, copied_at FROM sync_copies WHERE account_id = ?1 ORDER BY revision DESC";

const READ_WORKSPACE: &str =
    "SELECT state, updated_at FROM playground_workspaces WHERE account_id = ?1";

const READ_REVIEWS: &str = "SELECT addon_id, rating, body, version, updated_at, reply, reply_author, reply_at, hidden \
     FROM reviews WHERE account_id = ?1 ORDER BY updated_at DESC";

const READ_REPORTS: &str = "SELECT addon_id, account_id AS review_author_id, reason, reported_at \
     FROM review_reports WHERE reporter_id = ?1 ORDER BY reported_at DESC";

const READ_USAGE: &str =
    "SELECT minutes, day, day_minutes, checked_in_at FROM usage WHERE account_id = ?1";

const READ_PHONE_INSTALLS: &str =
    "SELECT kind, addon_id, sent_at FROM phone_installs WHERE account_id = ?1 ORDER BY sent_at";

const READ_SYNC_DELETION: &str = "SELECT deleted_at FROM sync_deletions WHERE account_id = ?1";

const READ_STUDIO_FILES: &str =
    "SELECT hash, size, used_at FROM studio_files WHERE account_id = ?1 ORDER BY used_at";

const READ_STUDIO_SHARES: &str = "SELECT id, document, files, created_at, expires_at FROM studio_shares \
     WHERE account_id = ?1 ORDER BY created_at";

const DELETE_ACCOUNT: &str = "DELETE FROM accounts WHERE id = ?1";

/// Everything the service holds about one account, as it is stored.
#[derive(Default)]
pub struct Stored {
    pub account: Value,
    pub devices: Vec<SessionEntry>,
    pub sync: Value,
    pub sync_copies: Vec<Value>,
    pub sync_deletion: Value,
    pub workspace: Value,
    pub reviews: Vec<Value>,
    pub reports: Vec<Value>,
    pub phone_installs: Vec<Value>,
    pub studio_files: Vec<Value>,
    pub studio_shares: Vec<Value>,
    pub usage: Value,
    pub link: Value,
    pub badges: Value,
    pub support_threads: Value,
}

fn with_parsed(mut row: Value, key: &str) -> Value {
    let parsed = row[key]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok());

    if let Some(parsed) = parsed {
        row[key] = parsed;
    }

    row
}

/// The copy its owner gets. Tokens stay out of it, because a shared file could sign someone else in.
pub fn export(stored: Stored, now: i64) -> Value {
    json!({
        "exported_at": now,
        "account": stored.account,
        "devices": stored.devices,
        "sync": with_parsed(stored.sync, "document"),
        "sync_copies": stored.sync_copies.into_iter().map(|copy| with_parsed(copy, "document")).collect::<Vec<_>>(),
        "sync_deleted_at": stored.sync_deletion["deleted_at"],
        "workspace": with_parsed(stored.workspace, "state"),
        "reviews": stored.reviews,
        "review_reports": stored.reports,
        "phone_installs": stored.phone_installs,
        "studio_files": stored.studio_files,
        "studio_shares": stored.studio_shares,
        "usage": stored.usage,
        "github_login": stored.link["github_login"],
        "github_id": stored.link["github_id"],
        "badges": stored.badges,
        "support_threads": stored.support_threads,
    })
}

pub fn stored_keys(id: &str) -> [String; 3] {
    [
        format!("link:{id}"),
        crate::badges::earned_key(id),
        crate::support_scan::user_key(id),
    ]
}

async fn one(database: &D1Database, statement: &str, id: &str) -> Result<Value> {
    Ok(database
        .prepare(statement)
        .bind(&[id.into()])?
        .first::<Value>(None)
        .await?
        .unwrap_or_default())
}

async fn many<T: serde::de::DeserializeOwned>(
    database: &D1Database,
    statement: &str,
    id: &str,
) -> Result<Vec<T>> {
    database
        .prepare(statement)
        .bind(&[id.into()])?
        .all()
        .await?
        .results::<T>()
}

async fn kept(store: &KvStore, key: &str) -> Result<Value> {
    Ok(store.get(key).json::<Value>().await?.unwrap_or_default())
}

async fn read_stored(env: &Env, id: &str, own_hash: &str) -> Result<Stored> {
    let database = env.d1(DATABASE)?;
    let store = env.kv(LINKS)?;
    let [link, badges, support_threads] = stored_keys(id);
    let devices = many::<StoredSession>(&database, READ_DEVICES, id).await?;

    Ok(Stored {
        account: one(&database, READ_ACCOUNT, id).await?,
        devices: devices
            .iter()
            .map(|device| session_entry(device, own_hash))
            .collect(),
        sync: one(&database, READ_SYNC, id).await?,
        sync_copies: many(&database, READ_SYNC_COPIES, id).await?,
        sync_deletion: one(&database, READ_SYNC_DELETION, id).await?,
        workspace: one(&database, READ_WORKSPACE, id).await?,
        reviews: many(&database, READ_REVIEWS, id).await?,
        reports: many(&database, READ_REPORTS, id).await?,
        phone_installs: many(&database, READ_PHONE_INSTALLS, id).await?,
        studio_files: many(&database, READ_STUDIO_FILES, id).await?,
        studio_shares: many(&database, READ_STUDIO_SHARES, id).await?,
        usage: one(&database, READ_USAGE, id).await?,
        link: kept(&store, &link).await?,
        badges: kept(&store, &badges).await?,
        support_threads: kept(&store, &support_threads).await?,
    })
}

async fn delete_stored(env: &Env, account: &Account) -> Result<()> {
    let store = env.kv(LINKS)?;

    studio_files::forget_all(env, &account.id).await?;

    for key in stored_keys(&account.id) {
        store.delete(&key).await?;
    }

    env.d1(DATABASE)?
        .prepare(DELETE_ACCOUNT)
        .bind(&[account.id.as_str().into()])?
        .run()
        .await?;

    Ok(())
}

async fn respond(request: Request, context: RouteContext<()>) -> Result<Response> {
    let (Some(account), Some(token)) = (
        caller(&context.env, &request).await?,
        bearer_token(&request)?,
    ) else {
        return signed_out();
    };

    match request.method() {
        Method::Get => {
            let stored = read_stored(&context.env, &account.id, &hex_sha256(&token)).await?;
            api::ok(&export(stored, now_ms()))
        }
        Method::Delete => {
            delete_stored(&context.env, &account).await?;
            api::ok(&json!({ "deleted": true }))
        }
        _ => error("method_not_allowed", "Use GET or DELETE.", 405),
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.on_async("/v1/account/data", respond)
}
