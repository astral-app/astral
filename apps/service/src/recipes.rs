use worker::{Request, Response, Result, RouteContext, Router};

use crate::addon_pictures::{BUCKET, DIGEST_HEADER, digest};
use crate::api::{error, public};
use crate::github_identity;

const ROUTE: &str = "/v1/recipes/:name";
const SIZE_LIMIT: usize = 1 << 20;
const KEPT: &str = "public, max-age=86400";
const EXTENSIONS: [&str; 2] = [".ipa-recipe", ".ipa-recipe.sig"];

/// Where a release's recipe or its signature is stored, or nothing when the name is neither.
pub fn recipe_key(name: &str) -> Option<String> {
    let version = EXTENSIONS
        .iter()
        .find_map(|extension| name.strip_suffix(extension))?
        .strip_prefix("astral-")?;
    let version = version.strip_suffix("-slim").unwrap_or(version);
    let known = version.starts_with(|first: char| first.is_ascii_digit())
        && version
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.');

    known.then(|| format!("recipes/{name}"))
}

async fn recipe(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let missing = || {
        error(
            "not_found",
            "There is no recipe of this astral version.",
            404,
        )
        .and_then(public)
    };

    let Some(key) = context.param("name").and_then(|name| recipe_key(name)) else {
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
    headers.set("content-type", "application/octet-stream")?;
    headers.set("cache-control", KEPT)?;

    public(answer)
}

async fn store(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if !github_identity::may_publish(&request).await? {
        return error(
            "forbidden",
            "Only astral's own workflows store recipes.",
            403,
        );
    }

    let sum = request.headers().get(DIGEST_HEADER)?.unwrap_or_default();
    let key = context.param("name").and_then(|name| recipe_key(name));

    let (Some(key), Some(sum)) = (key, digest(&sum)) else {
        return error("bad_request", "This is not a recipe of a release.", 400);
    };

    let bytes = request.bytes().await?;

    if bytes.is_empty() || bytes.len() > SIZE_LIMIT {
        return error("too_large", "The recipe is empty or over 1 MiB.", 413);
    }

    context
        .env
        .bucket(BUCKET)?
        .put(key, bytes)
        .sha256(sum)
        .execute()
        .await?;

    Ok(Response::empty()?.with_status(204))
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.get_async(ROUTE, recipe).put_async(ROUTE, store)
}
