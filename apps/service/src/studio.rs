use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use worker::{Method, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::api::{cors, error, now_ms, preflight};
use crate::{studio_files, studio_shares};

const DATABASE: &str = "INSTALLS";
const ROUTE: &str = "/v1/playground/workspace";
const MAX_STATE_BYTES: usize = 1 << 20;
const TOMBSTONE_MS: f64 = 90.0 * 86_400_000.0;
const READ_STATE: &str = "SELECT state FROM playground_workspaces WHERE account_id = ?1";

const WRITE_STATE: &str = "INSERT INTO playground_workspaces (account_id, state, updated_at) VALUES (?1, ?2, ?3) \
     ON CONFLICT (account_id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at";

const FORGET_STATE: &str = "DELETE FROM playground_workspaces WHERE account_id = ?1";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    pub id: String,
    #[serde(default)]
    pub updated: f64,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    #[serde(default)]
    pub updated: f64,
    #[serde(default)]
    pub plugins: Vec<Plugin>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub collections: Vec<Collection>,
    #[serde(default)]
    pub deleted: BTreeMap<String, f64>,
}

trait Stamped: Clone {
    fn id(&self) -> &str;
    fn updated(&self) -> f64;
}

impl Stamped for Plugin {
    fn id(&self) -> &str {
        &self.id
    }

    fn updated(&self) -> f64 {
        self.updated
    }
}

impl Stamped for Collection {
    fn id(&self) -> &str {
        &self.id
    }

    fn updated(&self) -> f64 {
        self.updated
    }
}

fn merge_by_id<T: Stamped>(incoming: &[T], stored: &[T], pick: impl Fn(&T, &T) -> T) -> Vec<T> {
    let mut seen = HashSet::new();
    let mut merged = Vec::new();

    for item in incoming {
        if !seen.insert(item.id().to_owned()) {
            continue;
        }

        let other = stored.iter().find(|candidate| candidate.id() == item.id());
        merged.push(other.map_or_else(|| item.clone(), |other| pick(item, other)));
    }

    for item in stored {
        if seen.insert(item.id().to_owned()) {
            merged.push(item.clone());
        }
    }

    merged
}

fn newer<T: Stamped>(incoming: &T, stored: &T) -> T {
    if stored.updated() > incoming.updated() {
        stored.clone()
    } else {
        incoming.clone()
    }
}

fn merge_collection(incoming: &Collection, stored: &Collection) -> Collection {
    let meta = newer(incoming, stored);

    Collection {
        plugins: merge_by_id(&incoming.plugins, &stored.plugins, newer),
        ..meta
    }
}

fn alive(deleted: &BTreeMap<String, f64>, id: &str, updated: f64) -> bool {
    deleted.get(id).is_none_or(|removed| *removed < updated)
}

fn newest_copies(collections: &[Collection]) -> BTreeMap<String, (usize, f64)> {
    let mut newest: BTreeMap<String, (usize, f64)> = BTreeMap::new();

    for (place, collection) in collections.iter().enumerate() {
        for plugin in &collection.plugins {
            let entry = newest
                .entry(plugin.id.clone())
                .or_insert((place, plugin.updated));

            if plugin.updated > entry.1 {
                *entry = (place, plugin.updated);
            }
        }
    }

    newest
}

pub fn merge(incoming: &State, stored: &State, now_ms: f64) -> State {
    let mut deleted = stored.deleted.clone();

    for (id, removed) in &incoming.deleted {
        let entry = deleted.entry(id.clone()).or_insert(*removed);
        *entry = entry.max(*removed);
    }

    let mut collections: Vec<_> =
        merge_by_id(&incoming.collections, &stored.collections, merge_collection)
            .into_iter()
            .filter(|collection| alive(&deleted, &collection.id, collection.updated))
            .collect();
    let newest = newest_copies(&collections);

    for (place, collection) in collections.iter_mut().enumerate() {
        collection.plugins.retain(|plugin| {
            alive(&deleted, &plugin.id, plugin.updated)
                && newest
                    .get(&plugin.id)
                    .is_none_or(|(home, _)| *home == place)
        });
    }

    deleted.retain(|_, removed| *removed > now_ms - TOMBSTONE_MS);

    State {
        collections,
        deleted,
    }
}

async fn stored_state(context: &RouteContext<()>, id: &str) -> Result<State> {
    let text = context
        .d1(DATABASE)?
        .prepare(READ_STATE)
        .bind(&[id.into()])?
        .first::<String>(Some("state"))
        .await?;

    Ok(text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

async fn respond(mut request: Request, context: &RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let id = account.id;

    match request.method() {
        Method::Get => Response::from_json(&stored_state(context, &id).await?),
        Method::Put => {
            let body = request.bytes().await?;

            if body.len() > MAX_STATE_BYTES {
                return error(
                    "workspace_too_large",
                    "The workspace is larger than 1 MB.",
                    413,
                );
            }

            let Ok(incoming) = serde_json::from_slice::<State>(&body) else {
                return error("invalid_request", "Not a playground workspace.", 400);
            };

            let now = now_ms() as f64;
            let merged = merge(&incoming, &stored_state(context, &id).await?, now);
            let text = serde_json::to_string(&merged)?;

            if text.len() > MAX_STATE_BYTES {
                return error(
                    "workspace_too_large",
                    "The workspace is larger than 1 MB.",
                    413,
                );
            }

            context
                .d1(DATABASE)?
                .prepare(WRITE_STATE)
                .bind(&[id.as_str().into(), text.as_str().into(), now.into()])?
                .run()
                .await?;
            Response::from_json(&merged)
        }
        Method::Delete => {
            studio_shares::forget_all(&context.env, &id).await?;
            studio_files::forget_all(&context.env, &id).await?;
            context
                .d1(DATABASE)?
                .prepare(FORGET_STATE)
                .bind(&[id.as_str().into()])?
                .run()
                .await?;
            Response::from_json(&json!({ "deleted": true }))
        }
        _ => error("method_not_allowed", "Use GET, PUT or DELETE.", 405),
    }
}

async fn handle(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = respond(request.clone()?, &context).await?;

    cors(&request, response)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router.on_async(ROUTE, handle)
}
