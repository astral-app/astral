use worker::{Cache, Response, Result};

use crate::linked_roles::console_error;

const ADDRESS: &str = "https://api.astral.llc/cached/";

/// Answers from Cloudflare's cache, or makes the answer and keeps it as long as its cache-control says.
pub async fn shared(name: &str, make: impl AsyncFnOnce() -> Result<Response>) -> Result<Response> {
    let cache = Cache::default();
    let address = format!("{ADDRESS}{name}");

    match cache.get(address.as_str(), false).await {
        Ok(Some(kept)) => return Ok(kept),
        Ok(None) => {}
        Err(error) => console_error(&format!("Failed to read cached {name}: {error}")),
    }

    let mut answer = make().await?;
    let copy = answer.cloned()?;

    if let Err(error) = cache.put(address.as_str(), copy).await {
        console_error(&format!("Failed to cache {name}: {error}"));
    }

    Ok(answer)
}
