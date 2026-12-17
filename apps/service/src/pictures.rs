use worker::{Fetch, Request, Response, Result, RouteContext, Router, Url};

use crate::api::{cors, error, origin_allowed};

const ROUTE: &str = "/v1/studio/picture/*path";
const PREFIX: &str = "/v1/studio/picture/";
const CDN: &str = "https://cdn.discordapp.com";
const ASSET_NAME: usize = 64;
const KEPT: &str = "public, max-age=31536000, immutable";

pub fn picture_url(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let digits =
        |text: &str| (15..=20).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let hash = |text: &str| {
        let name = text.strip_suffix(".png").unwrap_or(text);

        name.len() == ASSET_NAME
            && name
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };

    match parts[..] {
        [
            "media",
            "v1",
            "collectibles-shop",
            id,
            "static" | "animated",
        ] if digits(id) => Some(format!("{CDN}/{path}")),
        ["assets", "content", name] if hash(name) => Some(format!("{CDN}/{path}")),
        _ => None,
    }
}

async fn picture(request: Request, _context: RouteContext<()>) -> Result<Response> {
    let known = request
        .headers()
        .get("origin")?
        .is_some_and(|origin| origin_allowed(&origin));
    let path = request.path();
    let Some(target) = path
        .strip_prefix(PREFIX)
        .filter(|_| known)
        .and_then(picture_url)
    else {
        return cors(
            &request,
            error("not_found", "There is no such picture.", 404)?,
        );
    };
    let found = Fetch::Url(Url::parse(&target)?).send().await?;
    let kind = found.headers().get("content-type")?.unwrap_or_default();

    if found.status_code() != 200 || !kind.starts_with("image/") {
        return cors(
            &request,
            error("not_found", "Discord has no such picture.", 404)?,
        );
    }

    let mut answer = Response::from_body(found.body().clone())?;
    let headers = answer.headers_mut();
    headers.set("content-type", &kind)?;
    headers.set("cache-control", KEPT)?;
    headers.set("x-content-type-options", "nosniff")?;

    cors(&request, answer)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.get_async(ROUTE, picture)
}
