use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{Headers, KvStore, Request, Response, Result, RouteContext, Router};

use crate::roles::Standing;

const BADGE_BASE: &str = "https://api.astral.llc/v1/badges/";
const BADGE_CACHE_SECONDS: u64 = 3_600;
const ICON_CACHE_SECONDS: u64 = 604_800;
const ICON_VERSION: u32 = 2;
const SPONSOR_ICON: &[u8] = include_bytes!("../assets/badge-sponsor.png");
const CONTRIBUTOR_ICON: &[u8] = include_bytes!("../assets/badge-contributor.png");
const ADDON_DEVELOPER_ICON: &[u8] = include_bytes!("../assets/badge-addon-developer.png");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Earned {
    pub sponsor: bool,
    pub contributor: bool,
    pub addon_developer: bool,
}

impl From<Standing> for Earned {
    fn from(standing: Standing) -> Self {
        Self {
            sponsor: standing.sponsor,
            contributor: standing.contribution.contributor(),
            addon_developer: standing.contribution.addon_developer(),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Badge {
    pub id: &'static str,
    pub description: &'static str,
    pub icon: String,
}

fn badge(id: &'static str, description: &'static str) -> Badge {
    Badge {
        id,
        description,
        icon: format!("{BADGE_BASE}{id}.png?v={ICON_VERSION}"),
    }
}

pub fn badges_of(earned: Earned) -> Vec<Badge> {
    [
        (earned.sponsor, "sponsor", "astral Sponsor"),
        (earned.contributor, "contributor", "astral Contributor"),
        (
            earned.addon_developer,
            "addon-developer",
            "astral Addon Developer",
        ),
    ]
    .into_iter()
    .filter(|(held, _, _)| *held)
    .map(|(_, id, description)| badge(id, description))
    .collect()
}

pub fn icon_of(name: &str) -> Option<&'static [u8]> {
    match name {
        "sponsor.png" => Some(SPONSOR_ICON),
        "contributor.png" => Some(CONTRIBUTOR_ICON),
        "addon-developer.png" => Some(ADDON_DEVELOPER_ICON),
        _ => None,
    }
}

pub fn earned_key(discord_id: &str) -> String {
    format!("earned:{discord_id}")
}

pub async fn earned(store: &KvStore, discord_id: &str) -> Earned {
    store
        .get(&earned_key(discord_id))
        .json::<Earned>()
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
}

pub async fn remember(store: &KvStore, discord_id: &str, standing: Standing) -> Result<()> {
    let key = earned_key(discord_id);
    let earned = Earned::from(standing);

    if store.get(&key).json::<Earned>().await? == Some(earned) {
        return Ok(());
    }

    store
        .put(&key, serde_json::to_string(&earned)?)?
        .execute()
        .await?;

    Ok(())
}

fn cached(mut response: Response, seconds: u64) -> Result<Response> {
    response
        .headers_mut()
        .set("cache-control", &format!("public, max-age={seconds}"))?;

    Ok(response)
}

async fn user_badges(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(discord_id) = context
        .param("id")
        .filter(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
        .cloned()
    else {
        return Response::error("Not a Discord user id", 400);
    };

    let store = context.kv("LINKS")?;
    let earned = store
        .get(&earned_key(&discord_id))
        .json::<Earned>()
        .await?
        .unwrap_or_default();

    cached(
        Response::from_json(&json!({ "badges": badges_of(earned) }))?,
        BADGE_CACHE_SECONDS,
    )
}

async fn badge_icon(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(bytes) = context.param("name").and_then(|name| icon_of(name)) else {
        return Response::error("No such badge", 404);
    };

    let headers = Headers::new();
    headers.set("content-type", "image/png")?;
    headers.set("access-control-allow-origin", "*")?;

    cached(
        Response::from_bytes(bytes.to_vec())?.with_headers(headers),
        ICON_CACHE_SECONDS,
    )
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/users/:id/badges", user_badges)
        .get_async("/v1/badges/:name", badge_icon)
}
