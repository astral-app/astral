use worker::{Request, Response, Result, RouteContext, Router};

use crate::api::error;

const ROUTE: &str = "/v1/website/:name";
const BUCKET: &str = "BUILDS";
const DIGEST: usize = 64;
const EXTENSION: &str = ".tar.zst";
const KEPT: &str = "public, max-age=31536000, immutable";

/// The stored object of a website bundle, named by the digest of what it was built from.
pub fn bundle_key(name: &str) -> Option<String> {
    let digest = name.strip_suffix(EXTENSION)?;
    let known = digest.len() == DIGEST
        && digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));

    known.then(|| format!("website/{name}"))
}

async fn bundle(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let missing = || error("not_found", "There is no such bundle.", 404);
    let Some(key) = context.param("name").and_then(|name| bundle_key(name)) else {
        return missing();
    };
    let Some(object) = context.env.bucket(BUCKET)?.get(key).execute().await? else {
        return missing();
    };
    let Some(body) = object.body() else {
        return missing();
    };

    let mut answer = Response::from_body(body.response_body()?)?;
    let headers = answer.headers_mut();
    headers.set("content-type", "application/zstd")?;
    headers.set("content-length", &object.size().to_string())?;
    headers.set("cache-control", KEPT)?;

    Ok(answer)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.get_async(ROUTE, bundle).head_async(ROUTE, bundle)
}
