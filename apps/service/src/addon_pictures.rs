use worker::{HttpMetadata, Request, Response, Result, RouteContext, Router};

use crate::api::error;
use crate::github_identity;

const ROUTE: &str = "/v1/addon-pictures/*path";
pub const BUCKET: &str = "PICTURES";
const LIST: &str = "catalog/pictures.txt";
pub const DIGEST_HEADER: &str = "x-sha256";
const DIGEST_LENGTH: usize = 64;
const SIZE_LIMIT: usize = 4 << 20;
const PICTURE_KEPT: &str = "public, max-age=14400";
const LIST_KEPT: &str = "no-cache";

const TYPES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("avif", "image/avif"),
    ("jpg", "image/jpeg"),
];

fn plain(part: &str) -> bool {
    !part.is_empty()
        && !part.starts_with('.')
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// The type a stored picture is served as, or nothing when the path is not a pack's picture.
pub fn picture_type(path: &str) -> Option<&'static str> {
    let parts: Vec<&str> = path.split('/').collect();

    let (id, folder, name) = match parts.as_slice() {
        ["catalog", "emoji-packs", id, folder, name] => (id, folder, name),
        ["catalog", "bundles", id, "emoji-pack", folder, name] => (id, folder, name),
        _ => return None,
    };

    if !plain(id) || !plain(name) || !matches!(*folder, "emoji" | "animated") {
        return None;
    }

    let (_, extension) = name.rsplit_once('.')?;

    TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map(|(_, kind)| *kind)
}

/// Reads a SHA-256 written as 64 lowercase hex digits.
pub fn digest(text: &str) -> Option<Vec<u8>> {
    let known = text.len() == DIGEST_LENGTH
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));

    known.then(|| {
        (0..text.len())
            .step_by(2)
            .filter_map(|start| u8::from_str_radix(&text[start..start + 2], 16).ok())
            .collect()
    })
}

fn metadata(path: &str) -> Option<HttpMetadata> {
    let (kind, kept) = if path == LIST {
        ("text/plain; charset=utf-8", LIST_KEPT)
    } else {
        (picture_type(path)?, PICTURE_KEPT)
    };

    Some(HttpMetadata {
        content_type: Some(kind.to_owned()),
        cache_control: Some(kept.to_owned()),
        ..HttpMetadata::default()
    })
}

async fn store(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if !github_identity::may_publish(&request).await? {
        return error(
            "forbidden",
            "Only astral's own workflows store pictures.",
            403,
        );
    }

    let path = context.param("path").cloned().unwrap_or_default();
    let sum = request.headers().get(DIGEST_HEADER)?.unwrap_or_default();

    let (Some(metadata), Some(sum)) = (metadata(&path), digest(&sum)) else {
        return error("bad_request", "This is not a pack's picture.", 400);
    };

    let bytes = request.bytes().await?;

    if bytes.is_empty() || bytes.len() > SIZE_LIMIT {
        return error("too_large", "The picture is empty or over 4 MiB.", 413);
    }

    context
        .env
        .bucket(BUCKET)?
        .put(path, bytes)
        .http_metadata(metadata)
        .sha256(sum)
        .execute()
        .await?;

    Ok(Response::empty()?.with_status(204))
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.put_async(ROUTE, store)
}
