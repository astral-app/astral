pub mod closed_issue;
pub mod crash;
mod filing;
pub mod fixes;
pub mod issue_text;
mod ledger;
pub mod report;
pub mod versions;

use serde::Serialize;
use serde_json::{Value, json};
use worker::{
    Context, Env, Method, Request, RequestInit, Response, Result, RouteContext, Router, Url, event,
};

use ledger::{Fixed, Synced};
use report::{cleaned_report, valid_fingerprint};

const MAX_BODY: usize = 64 * 1024;
const RATE_LIMITER: &str = "REPORT_LIMIT";

pub(crate) fn error(message: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&json!({ "error": message }))?.with_status(status))
}

async fn within_limit(context: &RouteContext<()>, request: &Request) -> Result<bool> {
    let address = request
        .headers()
        .get("cf-connecting-ip")?
        .unwrap_or_default();

    Ok(context
        .rate_limiter(RATE_LIMITER)?
        .limit(address)
        .await?
        .success)
}

fn authorized(request: &Request, context: &RouteContext<()>) -> Result<bool> {
    let expected = context.secret("SYNC_TOKEN")?.to_string();
    let given = request.headers().get("authorization")?.unwrap_or_default();

    Ok(!expected.is_empty() && given == format!("Bearer {expected}"))
}

async fn ask<T: Serialize>(env: &Env, path: &str, body: &T) -> Result<Response> {
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_body(Some(serde_json::to_string(body)?.into()));

    env.durable_object(ledger::BINDING)?
        .id_from_name(ledger::NAME)?
        .get_stub()?
        .fetch_with_request(Request::new_with_init(
            &format!("https://ledger{path}"),
            &init,
        )?)
        .await
}

async fn submit(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if !within_limit(&context, &request).await? {
        return error("too many reports", 429);
    }

    let body = request.bytes().await?;

    if body.len() > MAX_BODY {
        return error("report too large", 413);
    }

    let Some(report) = serde_json::from_slice::<Value>(&body)
        .ok()
        .as_ref()
        .and_then(cleaned_report)
    else {
        return error("invalid report", 400);
    };

    ask(&context.env, "/report", &report).await
}

async fn lookup(_request: Request, context: RouteContext<()>) -> Result<Response> {
    let fingerprint = context.param("fingerprint").cloned().unwrap_or_default();

    if !valid_fingerprint(&fingerprint) {
        return error("invalid fingerprint", 400);
    }

    ask(&context.env, &format!("/crash/{fingerprint}"), &()).await
}

/// Says whether the last try to file crashes worked, for the nightly run that looks after it.
async fn filing(_request: Request, context: RouteContext<()>) -> Result<Response> {
    ask(&context.env, "/filing", &()).await
}

async fn pending(request: Request, context: RouteContext<()>) -> Result<Response> {
    if !authorized(&request, &context)? {
        return error("unauthorized", 401);
    }

    ask(&context.env, "/pending", &()).await
}

async fn synced(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if !authorized(&request, &context)? {
        return error("unauthorized", 401);
    }

    let synced = request.json::<Synced>().await.ok().filter(|synced| {
        valid_fingerprint(&synced.fingerprint) && synced.url.starts_with("https://github.com/")
    });

    match synced {
        Some(synced) => ask(&context.env, "/synced", &synced).await,
        None => error("invalid body", 400),
    }
}

async fn fixed(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if !authorized(&request, &context)? {
        return error("unauthorized", 401);
    }

    let fixed = request.json::<Fixed>().await.ok().filter(|fixed| {
        valid_fingerprint(&fixed.fingerprint) && fixed.fix.as_ref().is_none_or(|fix| fix.is_valid())
    });

    match fixed {
        Some(fixed) => ask(&context.env, "/fixed", &fixed).await,
        None => error("invalid body", 400),
    }
}

const FAVICON_URL: &str = "https://astral.llc/favicon.svg";
const PERMANENT_REDIRECT: u16 = 301;

fn favicon(_request: Request, _context: RouteContext<()>) -> Result<Response> {
    Response::redirect_with_status(Url::parse(FAVICON_URL)?, PERMANENT_REDIRECT)
}

#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> Result<Response> {
    Router::new()
        .post_async("/v1/reports", submit)
        .get_async("/v1/reports/:fingerprint", lookup)
        .get_async("/v1/filing", filing)
        .get_async("/v1/pending", pending)
        .post_async("/v1/synced", synced)
        .post_async("/v1/fixed", fixed)
        .get("/favicon.ico", favicon)
        .get("/favicon.svg", favicon)
        .run(request, env)
        .await
}
