use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, Env, Method, Request, Response, Result, RouteContext, Router, Url};

use crate::api::{
    self, bearer_token, cors, error, hex_sha256, now_ms, origin_allowed, preflight, random_hex,
};

use crate::linked_roles::{
    DISCORD_API, bearer, console_error, cookie_state, discord_token, page, query,
    redirect_with_state, send_json,
};

pub const REDIRECT_URI: &str = "https://api.astral.llc/discord/callback";
pub const SCOPES: [&str; 1] = ["identify"];
const DATABASE: &str = "INSTALLS";
const STATE_PREFIX: &str = "account";
pub const SESSION_IDLE_MS: i64 = 180 * 86_400_000;
const TOUCH_AFTER_MS: i64 = 3_600_000;
const MAX_CODE_LENGTH: usize = 512;
const MAX_DEVICE_CHARACTERS: usize = 64;
const SESSION_ID_LENGTH: usize = 16;
pub const WEB_DEVICE: &str = "astral.llc";

const UPSERT_ACCOUNT: &str = "INSERT INTO accounts (id, name, image, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4) \
     ON CONFLICT (id) DO UPDATE SET name = excluded.name, image = excluded.image, updated_at = excluded.updated_at";

const OPEN_SESSION: &str = "INSERT INTO sessions (token_hash, account_id, created_at, used_at, device) VALUES (?1, ?2, ?3, ?3, ?4)";

const LIST_SESSIONS: &str = "SELECT token_hash, device, created_at, used_at FROM sessions \
     WHERE account_id = ?1 AND used_at > ?2 ORDER BY used_at DESC LIMIT 100";

const CLOSE_LISTED_SESSION: &str =
    "DELETE FROM sessions WHERE account_id = ?1 AND substr(token_hash, 1, 16) = ?2";

const CLOSE_OTHER_SESSIONS: &str =
    "DELETE FROM sessions WHERE account_id = ?1 AND token_hash <> ?2";

const READ_SESSION: &str = "SELECT accounts.id AS id, accounts.name AS name, accounts.image AS image, sessions.used_at AS used_at \
     FROM sessions JOIN accounts ON accounts.id = sessions.account_id WHERE sessions.token_hash = ?1 AND sessions.used_at > ?2";

const TOUCH_SESSION: &str = "UPDATE sessions SET used_at = ?2 WHERE token_hash = ?1";
const CLOSE_SESSION: &str = "DELETE FROM sessions WHERE token_hash = ?1";
const FORGET_IDLE_SESSIONS: &str = "DELETE FROM sessions WHERE used_at <= ?1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Deserialize)]
struct SessionRow {
    id: String,
    name: String,
    image: Option<String>,
    used_at: f64,
}

#[derive(Deserialize)]
pub struct DiscordProfile {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub global_name: Option<String>,
    #[serde(default)]
    pub discriminator: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Deserialize)]
struct SignInRequest {
    code: String,
    #[serde(default)]
    device: Option<String>,
}

#[derive(Deserialize)]
pub struct StoredSession {
    pub token_hash: String,
    pub device: Option<String>,
    pub created_at: f64,
    pub used_at: f64,
}

/// A signed-in device as its owner sees it: named, but without anything that could sign in.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SessionEntry {
    pub id: String,
    pub device: Option<String>,
    pub created_at: i64,
    pub used_at: i64,
    pub current: bool,
}

pub fn session_entry(stored: &StoredSession, own_hash: &str) -> SessionEntry {
    SessionEntry {
        id: stored.token_hash.chars().take(SESSION_ID_LENGTH).collect(),
        device: stored.device.clone(),
        created_at: stored.created_at as i64,
        used_at: stored.used_at as i64,
        current: stored.token_hash == own_hash,
    }
}

pub fn is_session_id(id: &str) -> bool {
    id.len() == SESSION_ID_LENGTH && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn device_name(given: Option<&str>) -> Option<String> {
    let name: String = given?
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_DEVICE_CHARACTERS)
        .collect();
    let name = name.trim();

    (!name.is_empty()).then(|| name.to_owned())
}

pub fn avatar_url(profile: &DiscordProfile) -> String {
    if let Some(avatar) = &profile.avatar {
        let extension = if avatar.starts_with("a_") {
            "gif"
        } else {
            "png"
        };

        return format!(
            "https://cdn.discordapp.com/avatars/{}/{avatar}.{extension}",
            profile.id
        );
    }

    let index = match profile.discriminator.as_deref() {
        Some(discriminator) if discriminator != "0" => {
            discriminator.parse::<u64>().unwrap_or(0) % 5
        }
        _ => (profile.id.parse::<u64>().unwrap_or(0) >> 22) % 6,
    };

    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

pub fn account_of(profile: &DiscordProfile) -> Account {
    let name = profile
        .global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| profile.username.clone());

    Account {
        id: profile.id.clone(),
        name,
        image: Some(avatar_url(profile)),
    }
}

/// The signed-in account, as the service tells it to the studio and the app.
#[derive(Serialize)]
pub struct Caller<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub image: Option<&'a str>,
    pub role: &'static str,
}

impl<'a> From<&'a Account> for Caller<'a> {
    fn from(account: &'a Account) -> Self {
        Self {
            id: &account.id,
            name: &account.name,
            image: account.image.as_deref(),
            role: "user",
        }
    }
}

/// The answer to who is signed in.
#[derive(Serialize)]
pub struct Me<'a> {
    pub user: Caller<'a>,
}

pub fn return_allowed(target: &str) -> bool {
    Url::parse(target).is_ok_and(|url| origin_allowed(&url.origin().ascii_serialization()))
}

async fn discord_profile(env: &Env, code: &str) -> Result<DiscordProfile> {
    let tokens = discord_token(
        env,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
        ],
    )
    .await?;

    send_json(
        &format!("{DISCORD_API}/users/@me"),
        Method::Get,
        bearer(&tokens.access_token, "Bearer")?,
        None,
    )
    .await
}

async fn open_session(
    database: &D1Database,
    account: &Account,
    device: Option<&str>,
) -> Result<String> {
    let now = now_ms() as f64;
    database
        .prepare(UPSERT_ACCOUNT)
        .bind(&[
            account.id.as_str().into(),
            account.name.as_str().into(),
            account.image.as_deref().into(),
            now.into(),
        ])?
        .run()
        .await?;
    let token = random_hex(32);
    database
        .prepare(OPEN_SESSION)
        .bind(&[
            hex_sha256(&token).into(),
            account.id.as_str().into(),
            now.into(),
            device.into(),
        ])?
        .run()
        .await?;

    Ok(token)
}

async fn sign_in_with_code(
    env: &Env,
    code: &str,
    device: Option<&str>,
) -> Result<(String, Account)> {
    let account = account_of(&discord_profile(env, code).await?);
    let token = open_session(&env.d1(DATABASE)?, &account, device).await?;

    Ok((token, account))
}

pub async fn caller(env: &Env, request: &Request) -> Result<Option<Account>> {
    let Some(token) = bearer_token(request)? else {
        return Ok(None);
    };

    let database = env.d1(DATABASE)?;
    let hash = hex_sha256(&token);
    let now = now_ms();
    let row = database
        .prepare(READ_SESSION)
        .bind(&[
            hash.as_str().into(),
            ((now - SESSION_IDLE_MS) as f64).into(),
        ])?
        .first::<SessionRow>(None)
        .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    if now - row.used_at as i64 > TOUCH_AFTER_MS {
        database
            .prepare(TOUCH_SESSION)
            .bind(&[hash.as_str().into(), (now as f64).into()])?
            .run()
            .await?;
    }

    Ok(Some(Account {
        id: row.id,
        name: row.name,
        image: row.image,
    }))
}

pub fn signed_out() -> Result<Response> {
    error("unauthorized", "Sign in with Discord first.", 401)
}

async fn oauth_config(request: Request, context: RouteContext<()>) -> Result<Response> {
    let client_id = context.secret("DISCORD_CLIENT_ID")?.to_string();

    cors(
        &request,
        api::ok(&json!({ "clientId": client_id, "redirectUri": REDIRECT_URI, "scopes": SCOPES }))?,
    )
}

async fn sign_in(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Ok(body) = request.json::<SignInRequest>().await else {
        return error(
            "invalid_request",
            "Send the Discord authorization code.",
            400,
        );
    };

    if body.code.is_empty() || body.code.len() > MAX_CODE_LENGTH {
        return error(
            "invalid_request",
            "The Discord authorization code is invalid.",
            400,
        );
    }

    let device = device_name(body.device.as_deref());

    match sign_in_with_code(&context.env, &body.code, device.as_deref()).await {
        Ok((token, account)) => api::ok(&json!({ "token": token, "user": Caller::from(&account) })),
        Err(failure) => {
            console_error(&format!("Failed to sign in with a Discord code: {failure}"));
            error(
                "invalid_request",
                "The Discord authorization code is invalid or expired.",
                400,
            )
        }
    }
}

async fn me(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = match caller(&context.env, &request).await? {
        Some(account) => api::ok(&Me {
            user: Caller::from(&account),
        })?,
        None => signed_out()?,
    };

    cors(&request, response)
}

async fn sign_out(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    if let Some(token) = bearer_token(&request)? {
        context
            .d1(DATABASE)?
            .prepare(CLOSE_SESSION)
            .bind(&[hex_sha256(&token).into()])?
            .run()
            .await?;
    }

    cors(&request, api::ok(&json!({ "signedOut": true }))?)
}

async fn session_list(database: &D1Database, account: &str, own_hash: &str) -> Result<Response> {
    let stored = database
        .prepare(LIST_SESSIONS)
        .bind(&[account.into(), ((now_ms() - SESSION_IDLE_MS) as f64).into()])?
        .all()
        .await?
        .results::<StoredSession>()?;
    let sessions: Vec<SessionEntry> = stored
        .iter()
        .map(|session| session_entry(session, own_hash))
        .collect();

    api::ok(&json!({ "sessions": sessions }))
}

async fn sessions(request: Request, context: RouteContext<()>) -> Result<Response> {
    let (Some(account), Some(token)) = (
        caller(&context.env, &request).await?,
        bearer_token(&request)?,
    ) else {
        return signed_out();
    };

    let database = context.d1(DATABASE)?;
    let own_hash = hex_sha256(&token);
    let listed = context.param("id").map(String::as_str);

    let (statement, target) = match (request.method(), listed) {
        (Method::Get, None) => return session_list(&database, &account.id, &own_hash).await,
        (Method::Delete, None) => (CLOSE_OTHER_SESSIONS, own_hash.as_str()),
        (Method::Delete, Some(id)) if is_session_id(id) => (CLOSE_LISTED_SESSION, id),
        (Method::Delete, Some(_)) => return error("invalid_session", "Not a session id.", 400),
        _ => return error("method_not_allowed", "Use GET or DELETE.", 405),
    };

    database
        .prepare(statement)
        .bind(&[account.id.as_str().into(), target.into()])?
        .run()
        .await?;

    session_list(&database, &account.id, &own_hash).await
}

async fn web_start(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(target) = query(&request, "return")?.filter(|target| return_allowed(target)) else {
        return page(
            "Sign-in failed",
            "This sign-in link is not for astral.",
            400,
        );
    };

    let state = random_hex(24);
    crate::oauth_state::put(&context.env, &format!("{STATE_PREFIX}:{state}"), &target).await?;
    let mut location = Url::parse("https://discord.com/oauth2/authorize")?;
    location.query_pairs_mut().extend_pairs([
        (
            "client_id",
            context.secret("DISCORD_CLIENT_ID")?.to_string().as_str(),
        ),
        ("redirect_uri", REDIRECT_URI),
        ("response_type", "code"),
        ("scope", &SCOPES.join(" ")),
        ("state", &state),
    ]);

    redirect_with_state(location, &state)
}

pub async fn web_callback(
    request: &Request,
    context: &RouteContext<()>,
) -> Result<Option<Response>> {
    let Some(state) = query(request, "state")? else {
        return Ok(None);
    };

    let Some(target) =
        crate::oauth_state::take(&context.env, &format!("{STATE_PREFIX}:{state}")).await?
    else {
        return Ok(None);
    };

    if cookie_state(request)?.as_deref() != Some(state.as_str()) {
        return page(
            "Sign-in failed",
            "This sign-in expired. Start again from the addon studio.",
            400,
        )
        .map(Some);
    }

    let Some(code) = query(request, "code")? else {
        return page(
            "Sign-in cancelled",
            "Discord did not approve the sign-in.",
            400,
        )
        .map(Some);
    };

    let (token, _) = match sign_in_with_code(&context.env, &code, Some(WEB_DEVICE)).await {
        Ok(signed_in) => signed_in,
        Err(failure) => {
            console_error(&format!("Failed to sign in on the web: {failure}"));
            return page(
                "Sign-in failed",
                "Discord did not accept the sign-in. Try again.",
                400,
            )
            .map(Some);
        }
    };

    let mut location = Url::parse(&target)?;
    location.set_fragment(Some(&format!("astral-session={token}")));
    let headers = worker::Headers::new();
    headers.set("location", location.as_str())?;

    Ok(Some(
        Response::empty()?.with_status(302).with_headers(headers),
    ))
}

pub async fn forget_idle_sessions(env: &Env) {
    let forgotten = async {
        env.d1(DATABASE)?
            .prepare(FORGET_IDLE_SESSIONS)
            .bind(&[((now_ms() - SESSION_IDLE_MS) as f64).into()])?
            .run()
            .await
    };

    if let Err(failure) = forgotten.await {
        console_error(&format!("Failed to forget idle sessions: {failure}"));
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/account/oauth", oauth_config)
        .post_async("/v1/account/sign-in", sign_in)
        .on_async("/v1/account/me", me)
        .on_async("/v1/account/session", sign_out)
        .on_async("/v1/account/sessions", sessions)
        .on_async("/v1/account/sessions/:id", sessions)
        .get_async("/v1/account/web", web_start)
}
