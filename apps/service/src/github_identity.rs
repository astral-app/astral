use std::cell::RefCell;

use astral_github_app::crypto;
use serde::Deserialize;
use serde_json::{Value, json};
use worker::js_sys::Array;
use worker::{Fetch, Request, Result, Url};

use crate::api::now_ms;

const ISSUER: &str = "https://token.actions.githubusercontent.com";
const KEYS: &str = "https://token.actions.githubusercontent.com/.well-known/jwks";
const AUDIENCE: &str = "https://api.astral.llc";
const REPOSITORY: &str = "astral-app/astral";
const BRANCH: &str = "refs/heads/main";
const WORKFLOWS: [&str; 3] = ["beta.yml", "catalog.yml", "release.yml"];
const TOKEN_LIMIT: usize = 8 << 10;
const KEYS_KEPT_MS: i64 = 600_000;
const LEEWAY_SECONDS: i64 = 60;

thread_local! {
    static KNOWN_KEYS: RefCell<Option<(i64, Value)>> = const { RefCell::new(None) };
}

/// What GitHub says about the workflow run that asked for a token.
#[derive(Deserialize)]
pub struct Claims {
    iss: String,
    aud: String,
    repository: String,
    #[serde(rename = "ref")]
    branch: String,
    workflow_ref: String,
    #[serde(default)]
    pub run_id: String,
    #[serde(default)]
    pub run_attempt: String,
    exp: i64,
    nbf: i64,
}

impl Claims {
    /// Says whether a workflow of astral's own repository asked, at this second.
    pub fn is_ours(&self, now: i64) -> bool {
        self.iss == ISSUER
            && self.aud == AUDIENCE
            && self.repository == REPOSITORY
            && self.nbf <= now + LEEWAY_SECONDS
            && now < self.exp
    }

    pub fn on_main(&self) -> bool {
        self.branch == BRANCH
    }

    /// Says whether a publishing workflow of astral's main branch asked, at this second.
    pub fn may_publish(&self, now: i64) -> bool {
        let workflow = WORKFLOWS.iter().any(|name| {
            self.workflow_ref == format!("{REPOSITORY}/.github/workflows/{name}@{BRANCH}")
        });

        workflow && self.on_main() && self.is_ours(now)
    }
}

/// A token taken apart, with nothing about it checked yet.
pub struct Token<'a> {
    pub signed: &'a str,
    pub key: String,
    pub signature: Vec<u8>,
    pub claims: Claims,
}

fn sextet(byte: u8) -> Option<u32> {
    let value = match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'-' => 62,
        b'_' => 63,
        _ => return None,
    };

    Some(u32::from(value))
}

/// Decodes base64url without padding.
pub fn base64url(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);

    for group in text.as_bytes().chunks(4) {
        if group.len() == 1 {
            return None;
        }

        let mut bits = 0;

        for index in 0..4 {
            bits = bits << 6 | group.get(index).map_or(Some(0), |byte| sextet(*byte))?;
        }

        bytes.extend_from_slice(&bits.to_be_bytes()[1..group.len()]);
    }

    Some(bytes)
}

/// Takes a token apart, or refuses what is not an RS256 token.
pub fn read_token(token: &str) -> Option<Token<'_>> {
    let (signed, signature) = token.rsplit_once('.')?;
    let (header, claims) = signed.split_once('.')?;
    let header: Value = serde_json::from_slice(&base64url(header)?).ok()?;

    if header["alg"] != "RS256" {
        return None;
    }

    Some(Token {
        signed,
        key: header["kid"].as_str()?.to_owned(),
        signature: base64url(signature)?,
        claims: serde_json::from_slice(&base64url(claims)?).ok()?,
    })
}

async fn keys() -> Result<Value> {
    let now = now_ms();
    let kept = KNOWN_KEYS.with_borrow(|known| {
        known
            .as_ref()
            .filter(|(read, _)| now - read < KEYS_KEPT_MS)
            .map(|(_, keys)| keys.clone())
    });

    if let Some(keys) = kept {
        return Ok(keys);
    }

    let keys: Value = Fetch::Url(Url::parse(KEYS)?).send().await?.json().await?;
    KNOWN_KEYS.set(Some((now, keys.clone())));

    Ok(keys)
}

async fn signed_by(key: &Value, token: &Token<'_>) -> Result<bool> {
    let public = crypto::object(&json!({
        "kty": "RSA",
        "n": key["n"],
        "e": key["e"],
        "alg": "RS256",
        "ext": true,
    }))?;
    let uses = Array::of1(&"verify".into());
    let imported = crypto::subtle(
        "importKey",
        &[
            "jwk".into(),
            public,
            crypto::algorithm()?,
            false.into(),
            uses.into(),
        ],
    )
    .await?;
    let verified = crypto::subtle(
        "verify",
        &[
            crypto::algorithm()?,
            imported,
            crypto::bytes(&token.signature),
            crypto::bytes(token.signed.as_bytes()),
        ],
    )
    .await?;

    Ok(verified.is_truthy())
}

/// Reads who a request says it is from, once GitHub's signature on it holds.
pub async fn verified(request: &Request) -> Result<Option<Claims>> {
    let header = request.headers().get("authorization")?.unwrap_or_default();

    let Some(token) = header
        .strip_prefix("Bearer ")
        .filter(|token| token.len() <= TOKEN_LIMIT)
        .and_then(read_token)
    else {
        return Ok(None);
    };

    if !token.claims.is_ours(now_ms() / 1000) {
        return Ok(None);
    }

    let keys = keys().await?;

    let Some(key) = keys["keys"]
        .as_array()
        .and_then(|keys| keys.iter().find(|key| key["kid"] == token.key.as_str()))
    else {
        return Ok(None);
    };

    Ok(signed_by(key, &token).await?.then_some(token.claims))
}

/// Says whether a request comes from a workflow that may publish addons.
pub async fn may_publish(request: &Request) -> Result<bool> {
    Ok(verified(request)
        .await?
        .is_some_and(|claims| claims.may_publish(now_ms() / 1000)))
}
