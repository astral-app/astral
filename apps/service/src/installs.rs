use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use worker::{D1Database, Date, Env, Request, Response, Result, RouteContext, Router};

const DATABASE: &str = "INSTALLS";
const SEEN_SECONDS: f64 = 86_400.0;
const COUNTS_CACHE_SECONDS: u64 = 1800;
const MAX_ID_LENGTH: usize = 64;
const MAX_ADDONS: f64 = 4096.0;

const SECRET: &str = "DISCORD_CLIENT_SECRET";

const REMEMBER_SEEN: &str = "INSERT INTO install_seen (key, seen_at) SELECT ?1, ?2 \
     WHERE NOT EXISTS (SELECT 1 FROM install_seen WHERE key = ?4 AND seen_at >= ?3) \
     ON CONFLICT (key) DO UPDATE SET seen_at = excluded.seen_at WHERE install_seen.seen_at < ?3";

const COUNT_INSTALL: &str = "INSERT INTO install_counts (id, installs) SELECT ?1, 1 \
     WHERE EXISTS (SELECT 1 FROM install_counts WHERE id = ?1) OR (SELECT COUNT(*) FROM install_counts) < ?2 \
     ON CONFLICT (id) DO UPDATE SET installs = installs + 1";

const READ_COUNT: &str = "SELECT installs FROM install_counts WHERE id = ?1";
const READ_COUNTS: &str = "SELECT id, installs FROM install_counts";
const FORGET_SEEN: &str = "DELETE FROM install_seen WHERE seen_at < ?1";

pub type Counts = BTreeMap<String, u64>;

#[derive(Deserialize)]
struct CountRow {
    id: String,
    installs: u64,
}

pub fn is_addon_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LENGTH
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'_')
        })
}

/// Names a phone's address and an addon for one day. Without the secret nobody can try out which address it was.
pub fn seen_key(secret: &str, day: i64, id: &str, address: &str) -> String {
    let digest =
        Sha256::digest(format!("astral-installs\n{secret}\n{day}\n{id}\n{address}").as_bytes());

    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn now_seconds() -> f64 {
    (Date::now().as_millis() / 1000) as f64
}

/// Remembers the phone under today's key, unless it was already seen under yesterday's within a day.
async fn first_sighting(
    database: &D1Database,
    secret: &str,
    id: &str,
    address: &str,
) -> Result<bool> {
    let now = now_seconds();
    let today = (now / SEEN_SECONDS) as i64;
    let key = seen_key(secret, today, id, address);
    let yesterday = seen_key(secret, today - 1, id, address);
    let remembered = database
        .prepare(REMEMBER_SEEN)
        .bind(&[
            key.into(),
            now.into(),
            (now - SEEN_SECONDS).into(),
            yesterday.into(),
        ])?
        .run()
        .await?;

    Ok(remembered
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or(0)
        > 0)
}

async fn count_install(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(id) = context.param("id").filter(|id| is_addon_id(id)).cloned() else {
        return Response::error("Not an addon id", 400);
    };

    let database = context.d1(DATABASE)?;
    let address = request
        .headers()
        .get("cf-connecting-ip")?
        .unwrap_or_default();

    let secret = context.secret(SECRET)?.to_string();

    if first_sighting(&database, &secret, &id, &address).await? {
        database
            .prepare(COUNT_INSTALL)
            .bind(&[id.as_str().into(), MAX_ADDONS.into()])?
            .run()
            .await?;
    }

    let installs = database
        .prepare(READ_COUNT)
        .bind(&[id.as_str().into()])?
        .first::<u64>(Some("installs"))
        .await?
        .unwrap_or(0);

    Response::from_json(&json!({ "installs": installs }))
}

async fn install_counts(_request: Request, context: RouteContext<()>) -> Result<Response> {
    crate::edge_cache::shared("installs", COUNTS_CACHE_SECONDS, async || {
        read_counts(&context).await
    })
    .await
}

async fn read_counts(context: &RouteContext<()>) -> Result<String> {
    let rows = context
        .d1(DATABASE)?
        .prepare(READ_COUNTS)
        .all()
        .await?
        .results::<CountRow>()?;
    let counts: Counts = rows.into_iter().map(|row| (row.id, row.installs)).collect();

    Ok(serde_json::to_string(&counts)?)
}

pub async fn forget_old_sightings(env: &Env) {
    let forgotten = async {
        env.d1(DATABASE)?
            .prepare(FORGET_SEEN)
            .bind(&[(now_seconds() - SEEN_SECONDS).into()])?
            .run()
            .await
    };

    if let Err(error) = forgotten.await {
        crate::linked_roles::console_error(&format!("Failed to forget install sightings: {error}"));
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/addons/installs", install_counts)
        .post_async("/v1/addons/:id/installs", count_install)
}
