//! astral's GitHub App, as the servers use it: a key they keep buys a token that lasts an hour.

pub mod crypto;
pub mod key;

use std::cell::RefCell;

use serde_json::{Value, json};
use worker::{Date, Env, Fetch, Headers, Method, Request, RequestInit, Result};

pub const REPOSITORY: &str = "astral-app/astral";

/// The secret that holds the app's private key.
pub const KEY: &str = "GITHUB_APP_KEY";

const API: &str = "https://api.github.com";
const CLIENT: &str = "Iv23liZ3Zyk83mvc65Dj";
const AGENT: &str = "astral-app";
const TOKEN_KEPT_MS: u64 = 50 * 60 * 1000;

thread_local! {
    static KEPT: RefCell<Option<(u64, String)>> = const { RefCell::new(None) };
}

/// A connection to GitHub as the app.
pub struct GitHub {
    token: String,
}

async fn ask(token: &str, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
    let headers = Headers::new();
    headers.set("authorization", &format!("Bearer {token}"))?;
    headers.set("accept", "application/vnd.github+json")?;
    headers.set("user-agent", AGENT)?;
    let mut init = RequestInit::new();
    init.with_method(method.clone()).with_headers(headers);

    if let Some(body) = body {
        init.with_body(Some(body.to_string().into()));
    }

    let mut answer = Fetch::Request(Request::new_with_init(&format!("{API}{path}"), &init)?)
        .send()
        .await?;
    let text = answer.text().await.unwrap_or_default();

    if !(200..300).contains(&answer.status_code()) {
        return Err(format!(
            "GitHub answered {} to {} {path}: {text}",
            answer.status_code(),
            method.as_ref()
        )
        .into());
    }

    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Whether a server was given the key at all.
pub fn has_key(env: &Env) -> bool {
    env.secret(KEY).is_ok()
}

async fn bought(env: &Env, now: u64) -> Result<String> {
    let pem = env
        .secret(KEY)
        .map_err(|_| format!("the secret {KEY} is not set"))?
        .to_string();
    let private = key::pkcs8(&pem).ok_or_else(|| format!("{KEY} is not a key file"))?;
    let claim = key::claim(CLIENT, (now / 1000) as i64);
    let signature = crypto::signed(&private, claim.as_bytes()).await?;
    let own = key::token(&claim, &signature);
    let installation = ask(
        &own,
        Method::Get,
        &format!("/repos/{REPOSITORY}/installation"),
        None,
    )
    .await?;
    let path = format!("/app/installations/{}/access_tokens", installation["id"]);
    let answer = ask(&own, Method::Post, &path, Some(&json!({}))).await?;

    answer["token"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "GitHub gave no token".into())
}

impl GitHub {
    pub async fn sign_in(env: &Env) -> Result<Self> {
        let now = Date::now().as_millis();
        let kept = KEPT.with_borrow(|kept| {
            kept.as_ref()
                .filter(|(at, _)| now.saturating_sub(*at) < TOKEN_KEPT_MS)
                .map(|(_, token)| token.clone())
        });

        if let Some(token) = kept {
            return Ok(Self { token });
        }

        let token = bought(env, now).await?;
        KEPT.set(Some((now, token.clone())));

        Ok(Self { token })
    }

    /// Reads something, by its path after the API's address.
    pub async fn get(&self, path: &str) -> Result<Value> {
        ask(&self.token, Method::Get, path, None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value> {
        ask(&self.token, Method::Post, path, Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: &Value) -> Result<Value> {
        ask(&self.token, Method::Patch, path, Some(body)).await
    }
}
