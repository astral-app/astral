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
const SESSION_IDLE_MS: i64 = 180 * 86_400_000;
const TOUCH_AFTER_MS: i64 = 86_400_000;
const MAX_CODE_LENGTH: usize = 512;

const UPSERT_ACCOUNT: &str = "INSERT INTO accounts (id, name, image, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4) \
     ON CONFLICT (id) DO UPDATE SET name = excluded.name, image = excluded.image, updated_at = excluded.updated_at";

const OPEN_SESSION: &str =
    "INSERT INTO sessions (token_hash, account_id, created_at, used_at) VALUES (?1, ?2, ?3, ?3)";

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

async fn open_session(database: &D1Database, account: &Account) -> Result<String> {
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
        ])?
        .run()
        .await?;

    Ok(token)
}

async fn sign_in_with_code(env: &Env, code: &str) -> Result<(String, Account)> {
    let account = account_of(&discord_profile(env, code).await?);
    let token = open_session(&env.d1(DATABASE)?, &account).await?;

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

    match sign_in_with_code(&context.env, &body.code).await {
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

    let (token, _) = match sign_in_with_code(&context.env, &code).await {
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
        .get_async("/v1/account/web", web_start)
}
