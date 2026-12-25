pub use astral_studio_projects::merge::{Collection, Plugin, State, merge};
use serde_json::json;
use worker::{Method, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::api::{cors, error, now_ms, preflight};
use crate::{studio_files, studio_shares};

const DATABASE: &str = "INSTALLS";
const ROUTE: &str = "/v1/playground/workspace";
const MAX_STATE_BYTES: usize = 1 << 20;
const READ_STATE: &str = "SELECT state FROM playground_workspaces WHERE account_id = ?1";

const WRITE_STATE: &str = "INSERT INTO playground_workspaces (account_id, state, updated_at) VALUES (?1, ?2, ?3) \
     ON CONFLICT (account_id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at";

const FORGET_STATE: &str = "DELETE FROM playground_workspaces WHERE account_id = ?1";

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
