use std::collections::BTreeMap;

use serde_json::json;
use sha2::{Digest, Sha256};
use worker::{KvStore, Request, Response, Result, RouteContext, Router};

const COUNTS_KEY: &str = "installs";
const SEEN_PREFIX: &str = "installs-seen:";
const SEEN_SECONDS: u64 = 86_400;
const COUNTS_CACHE_SECONDS: u64 = 300;
const MAX_ID_LENGTH: usize = 64;
const MAX_ADDONS: usize = 4096;

pub type Counts = BTreeMap<String, u64>;

pub fn is_addon_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LENGTH
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'_'))
}

pub fn counted(mut counts: Counts, id: &str) -> Counts {
    if counts.contains_key(id) || counts.len() < MAX_ADDONS {
        *counts.entry(id.to_owned()).or_default() += 1;
    }
    counts
}

pub fn seen_key(id: &str, address: &str) -> String {
    let digest = Sha256::digest(format!("{id}\n{address}").as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{SEEN_PREFIX}{hex}")
}

async fn read_counts(store: &KvStore) -> Result<Counts> {
    Ok(store.get(COUNTS_KEY).json::<Counts>().await?.unwrap_or_default())
}

async fn count_install(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(id) = context.param("id").filter(|id| is_addon_id(id)).cloned() else {
        return Response::error("Not an addon id", 400);
    };
    let store = context.kv("LINKS")?;
    let address = request.headers().get("cf-connecting-ip")?.unwrap_or_default();
    let seen = seen_key(&id, &address);
    let mut counts = read_counts(&store).await?;
    if store.get(&seen).text().await?.is_none() {
        counts = counted(counts, &id);
        store.put(COUNTS_KEY, serde_json::to_string(&counts)?)?.execute().await?;
        store.put(&seen, "1")?.expiration_ttl(SEEN_SECONDS).execute().await?;
    }
    Response::from_json(&json!({ "installs": counts.get(&id).copied().unwrap_or(0) }))
}

async fn install_counts(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let counts = read_counts(&context.kv("LINKS")?).await?;
    let mut response = Response::from_json(&counts)?;
    response
        .headers_mut()
        .set("cache-control", &format!("public, max-age={COUNTS_CACHE_SECONDS}"))?;
    Ok(response)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/addons/installs", install_counts)
        .post_async("/v1/addons/:id/installs", count_install)
}
