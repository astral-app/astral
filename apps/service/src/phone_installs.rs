use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, Env, Method, Request, Response, Result, RouteContext, Router};

use crate::account::{Account, SESSION_IDLE_MS, WEB_DEVICE, caller, signed_out};
use crate::api::{self, cors, error, now_ms, preflight};
use crate::installs::is_addon_id;
use crate::linked_roles::console_error;

const DATABASE: &str = "INSTALLS";
const KEPT_MS: i64 = 86_400_000;
const MAX_WAITING: f64 = 20.0;
const MAX_REQUEST_BYTES: usize = 1024;

const KINDS: [&str; 8] = [
    "plugin",
    "theme",
    "icon-pack",
    "emoji-pack",
    "font-pack",
    "sound-pack",
    "shader",
    "bundle",
];

const SEND: &str = "INSERT INTO phone_installs (account_id, kind, addon_id, sent_at) SELECT ?1, ?2, ?3, ?4 \
     WHERE (SELECT COUNT(*) FROM phone_installs WHERE account_id = ?1 AND sent_at > ?5 \
     AND NOT (kind = ?2 AND addon_id = ?3)) < ?6 \
     ON CONFLICT (account_id, kind, addon_id) DO UPDATE SET sent_at = excluded.sent_at";

const READ_WAITING: &str = "SELECT kind, addon_id AS id, sent_at FROM phone_installs \
     WHERE account_id = ?1 AND sent_at > ?2 ORDER BY sent_at";

const COUNT_PHONES: &str = "SELECT COUNT(*) AS phones FROM sessions \
     WHERE account_id = ?1 AND used_at > ?2 AND device IS NOT ?3";

const SETTLE: &str =
    "DELETE FROM phone_installs WHERE account_id = ?1 AND kind = ?2 AND addon_id = ?3";

const FORGET_OLD: &str = "DELETE FROM phone_installs WHERE sent_at <= ?1";

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Sent {
    pub kind: String,
    pub id: String,
}

#[derive(Serialize, Deserialize)]
struct Waiting {
    kind: String,
    id: String,
    sent_at: i64,
}

fn is_addon(kind: &str, id: &str) -> bool {
    KINDS.contains(&kind) && is_addon_id(id)
}

pub fn read_sent(body: &[u8]) -> Option<Sent> {
    if body.len() > MAX_REQUEST_BYTES {
        return None;
    }

    serde_json::from_slice::<Sent>(body)
        .ok()
        .filter(|sent| is_addon(&sent.kind, &sent.id))
}

fn oldest_kept() -> f64 {
    (now_ms() - KEPT_MS) as f64
}

async fn waiting(database: &D1Database, account: &Account) -> Result<Response> {
    let installs = database
        .prepare(READ_WAITING)
        .bind(&[account.id.as_str().into(), oldest_kept().into()])?
        .all()
        .await?
        .results::<Waiting>()?;

    api::ok(&json!({ "installs": installs }))
}

async fn phones(database: &D1Database, account: &Account) -> Result<u64> {
    Ok(database
        .prepare(COUNT_PHONES)
        .bind(&[
            account.id.as_str().into(),
            ((now_ms() - SESSION_IDLE_MS) as f64).into(),
            WEB_DEVICE.into(),
        ])?
        .first::<u64>(Some("phones"))
        .await?
        .unwrap_or(0))
}

async fn send(database: &D1Database, account: &Account, sent: &Sent) -> Result<Response> {
    if phones(database, account).await? == 0 {
        return error(
            "no_phone",
            "No phone is signed in with this account. Open astral's settings on your phone, then Sync, and sign in.",
            409,
        );
    }

    let written = database
        .prepare(SEND)
        .bind(&[
            account.id.as_str().into(),
            sent.kind.as_str().into(),
            sent.id.as_str().into(),
            (now_ms() as f64).into(),
            oldest_kept().into(),
            MAX_WAITING.into(),
        ])?
        .run()
        .await?
        .meta()?
        .and_then(|meta| meta.changes)
        .unwrap_or(0);

    if written == 0 {
        return error(
            "too_many_waiting",
            "Your phone has too many addons waiting. Open Discord there first.",
            429,
        );
    }

    api::ok(&json!({ "sent": true }))
}

async fn respond(request: &mut Request, context: &RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, request).await? else {
        return signed_out();
    };

    let database = context.d1(DATABASE)?;

    match request.method() {
        Method::Get => waiting(&database, &account).await,
        Method::Post => match read_sent(&request.bytes().await?) {
            Some(sent) => send(&database, &account, &sent).await,
            None => error("invalid_addon", "Send { kind, id }.", 400),
        },
        _ => error("method_not_allowed", "Use GET or POST.", 405),
    }
}

async fn installs(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = respond(&mut request, &context).await?;

    cors(&request, response)
}

async fn settle(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let (Some(kind), Some(id)) = (context.param("kind"), context.param("id")) else {
        return error("invalid_addon", "Not an addon.", 400);
    };

    if !is_addon(kind, id) {
        return error("invalid_addon", "Not an addon.", 400);
    }

    context
        .d1(DATABASE)?
        .prepare(SETTLE)
        .bind(&[
            account.id.as_str().into(),
            kind.as_str().into(),
            id.as_str().into(),
        ])?
        .run()
        .await?;

    api::ok(&json!({ "settled": true }))
}

pub async fn forget_old(env: &Env) {
    let forgotten = async {
        env.d1(DATABASE)?
            .prepare(FORGET_OLD)
            .bind(&[oldest_kept().into()])?
            .run()
            .await
    };

    if let Err(failure) = forgotten.await {
        console_error(&format!("Failed to forget old phone installs: {failure}"));
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .on_async("/v1/account/installs", installs)
        .delete_async("/v1/account/installs/:kind/:id", settle)
}
