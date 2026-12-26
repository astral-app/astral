use serde::{Deserialize, Serialize};
use worker::{Env, Method, Request, Response, Result, RouteContext, Router};

use crate::api::{cors, error, hex_sha256, preflight, random_hex};
use crate::linked_roles::query;
use crate::oauth_state;

const ROUTE: &str = "/v1/studio/signal";
const CODE_ROUTE: &str = "/v1/studio/signal/:code";
const ANSWER_ROUTE: &str = "/v1/studio/signal/:code/answer";
const LIMITER: &str = "RELAY_LIMIT";
const CODE_LENGTH: usize = 8;
const MEETING_CODE_LENGTH: usize = 26;
const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_DESCRIPTION_BYTES: usize = 16 * 1024;
const OFFER_PREFIX: &str = "signal-offer:";
const ANSWER_PREFIX: &str = "signal-answer:";
const SECRET_PREFIX: &str = "signal-secret:";
const SECRET_BYTES: usize = 16;

#[derive(Serialize)]
struct Offered {
    offer: String,
}

/// A page's description. Two studios that lost each other bring the code they agreed on, too long to be guessed.
#[derive(Deserialize)]
struct Offering {
    offer: String,
    #[serde(default)]
    code: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Answered {
    answer: String,
}

/// A new pairing: the code the phone's owner types in, and what lets the page read the answer.
#[derive(Serialize)]
struct Paired {
    code: String,
    secret: String,
}

pub fn valid_code(code: &str) -> bool {
    matches!(code.len(), CODE_LENGTH | MEETING_CODE_LENGTH)
        && code.bytes().all(|byte| CODE_ALPHABET.contains(&byte))
}

/// Whether a page may choose this code itself.
pub fn valid_meeting_code(code: &str) -> bool {
    code.len() == MEETING_CODE_LENGTH && valid_code(code)
}

pub fn code_from(random: &[u8; CODE_LENGTH]) -> String {
    random
        .iter()
        .map(|byte| char::from(CODE_ALPHABET[usize::from(byte % 32)]))
        .collect()
}

pub fn description_fits(description: &str) -> bool {
    !description.is_empty() && description.len() <= MAX_DESCRIPTION_BYTES
}

fn random_code() -> String {
    let mut random = [0u8; CODE_LENGTH];
    getrandom::getrandom(&mut random).expect("the runtime provides randomness");

    code_from(&random)
}

async fn limited(env: &Env, key: &str) -> Result<bool> {
    Ok(!env
        .rate_limiter(LIMITER)?
        .limit(key.to_owned())
        .await?
        .success)
}

fn client_address(request: &Request) -> Result<String> {
    Ok(request
        .headers()
        .get("cf-connecting-ip")?
        .unwrap_or_default())
}

fn code_of(context: &RouteContext<()>) -> Option<String> {
    context
        .param("code")
        .map(|code| code.to_ascii_uppercase())
        .filter(|code| valid_code(code))
}

async fn offer(mut request: Request, context: &RouteContext<()>) -> Result<Response> {
    if limited(&context.env, &client_address(&request)?).await? {
        return error("rate_limited", "Too many pairing attempts.", 429);
    }

    let Ok(offered) = request.json::<Offering>().await else {
        return error(
            "invalid_request",
            "Send the page's session description.",
            400,
        );
    };

    if !description_fits(&offered.offer) {
        return error(
            "invalid_request",
            "The session description is too large.",
            413,
        );
    }

    let code = match offered.code {
        Some(code) if valid_meeting_code(&code) => code,
        Some(_) => return error("invalid_code", "That is not a meeting code.", 400),
        None => random_code(),
    };
    let secret = random_hex(SECRET_BYTES);
    oauth_state::put(
        &context.env,
        &format!("{OFFER_PREFIX}{code}"),
        &offered.offer,
    )
    .await?;
    oauth_state::put(
        &context.env,
        &format!("{SECRET_PREFIX}{code}"),
        &hex_sha256(&secret),
    )
    .await?;

    Response::from_json(&Paired { code, secret })
}

async fn take_offer(request: &Request, context: &RouteContext<()>) -> Result<Response> {
    if limited(&context.env, &client_address(request)?).await? {
        return error("rate_limited", "Too many pairing attempts.", 429);
    }

    let Some(code) = code_of(context) else {
        return error("invalid_code", "That is not a pairing code.", 400);
    };

    match oauth_state::take(&context.env, &format!("{OFFER_PREFIX}{code}")).await? {
        Some(offer) => Response::from_json(&Offered { offer }),
        None => error("unknown_code", "No studio is waiting with that code.", 404),
    }
}

async fn answer(mut request: Request, context: &RouteContext<()>) -> Result<Response> {
    if limited(&context.env, &client_address(&request)?).await? {
        return error("rate_limited", "Too many pairing attempts.", 429);
    }

    let Some(code) = code_of(context) else {
        return error("invalid_code", "That is not a pairing code.", 400);
    };

    let Ok(answered) = request.json::<Answered>().await else {
        return error(
            "invalid_request",
            "Send the phone's session description.",
            400,
        );
    };

    if !description_fits(&answered.answer) {
        return error(
            "invalid_request",
            "The session description is too large.",
            413,
        );
    }

    oauth_state::put(
        &context.env,
        &format!("{ANSWER_PREFIX}{code}"),
        &answered.answer,
    )
    .await?;

    Ok(Response::empty()?.with_status(204))
}

async fn take_answer(request: &Request, context: &RouteContext<()>) -> Result<Response> {
    let Some(code) = code_of(context) else {
        return error("invalid_code", "That is not a pairing code.", 400);
    };

    let secret = query(request, "secret")?.unwrap_or_default();
    let expected = oauth_state::read(&context.env, &format!("{SECRET_PREFIX}{code}")).await?;

    if expected.as_deref() != Some(hex_sha256(&secret).as_str()) {
        return error("unknown_code", "This pairing belongs to another page.", 404);
    }

    match oauth_state::take(&context.env, &format!("{ANSWER_PREFIX}{code}")).await? {
        Some(answer) => Response::from_json(&Answered { answer }),
        None => Ok(Response::empty()?.with_status(204)),
    }
}

async fn handle(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = match request.method() {
        Method::Post => offer(request.clone()?, &context).await?,
        _ => error("not_found", "Not a signalling route.", 404)?,
    };

    cors(&request, response)
}

async fn handle_code(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = match request.method() {
        Method::Get => take_offer(&request, &context).await?,
        Method::Put => answer(request.clone()?, &context).await?,
        _ => error("not_found", "Not a signalling route.", 404)?,
    };

    cors(&request, response)
}

async fn handle_answer(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = take_answer(&request, &context).await?;

    cors(&request, response)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .post_async(ROUTE, handle)
        .options_async(ROUTE, handle)
        .get_async(CODE_ROUTE, handle_code)
        .put_async(CODE_ROUTE, handle_code)
        .options_async(CODE_ROUTE, handle_code)
        .get_async(ANSWER_ROUTE, handle_answer)
        .options_async(ANSWER_ROUTE, handle_answer)
}
