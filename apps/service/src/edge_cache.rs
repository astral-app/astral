use worker::{Cache, Response, Result};

use crate::linked_roles::console_error;

const ADDRESS: &str = "https://api.astral.llc/cached/";

/// Answers from Cloudflare's cache, or makes the JSON and keeps it for some seconds.
pub async fn shared(
    name: &str,
    seconds: u64,
    make: impl AsyncFnOnce() -> Result<String>,
) -> Result<Response> {
    let cache = Cache::default();
    let address = format!("{ADDRESS}{name}");

    match cache.get(address.as_str(), false).await {
        Ok(Some(mut kept)) => return answer(kept.text().await?, seconds),
        Ok(None) => {}
        Err(error) => console_error(&format!("Failed to read cached {name}: {error}")),
    }

    let json = make().await?;

    if let Err(error) = cache
        .put(address.as_str(), answer(json.clone(), seconds)?)
        .await
    {
        console_error(&format!("Failed to cache {name}: {error}"));
    }

    answer(json, seconds)
}

fn answer(json: String, seconds: u64) -> Result<Response> {
    let mut response = Response::ok(json)?;
    let headers = response.headers_mut();
    headers.set("content-type", "application/json")?;
    headers.set("cache-control", &format!("public, max-age={seconds}"))?;

    crate::api::public(response)
}
