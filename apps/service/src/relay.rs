use std::collections::BTreeMap;

use futures_util::TryStreamExt;
use serde::{Deserialize, Serialize};
use worker::wasm_bindgen::JsValue;
use worker::{
    Fetch, Headers, Method, Request, RequestInit, RequestRedirect, Response, Result, RouteContext,
    Router, Url, js_sys,
};

use crate::account::{caller, signed_out};
use crate::api::{cors, error, preflight};

const ROUTE: &str = "/v1/studio/relay";
const LIMITER: &str = "RELAY_LIMIT";
const ASKED: &str = "x-relay-request";
const ANSWERED: &str = "x-relay-answer";
const USER_AGENT: &str = "astral-studio";
const MAX_REQUEST_BYTES: usize = 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const OWN_ZONES: [&str; 2] = ["astral.llc", "dylib.dev"];
const DROPPED_REQUEST_HEADERS: [&str; 6] = [
    "host",
    "content-length",
    "connection",
    "transfer-encoding",
    "upgrade",
    "x-forwarded-for",
];
const DROPPED_RESPONSE_HEADERS: [&str; 4] = [
    "set-cookie",
    "content-encoding",
    "content-length",
    "transfer-encoding",
];

#[derive(Deserialize)]
pub struct Asked {
    pub url: String,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct Answered {
    status: u16,
    url: String,
    headers: BTreeMap<String, String>,
}

pub fn public_target(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    let host = url.domain()?.trim_end_matches('.').to_ascii_lowercase();
    let own = OWN_ZONES
        .iter()
        .any(|zone| host == *zone || host.ends_with(&format!(".{zone}")));
    let named = host.contains('.')
        && ![".local", ".internal", ".localhost", ".arpa"]
            .iter()
            .any(|suffix| host.ends_with(suffix));

    (url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && named
        && !own)
        .then_some(url)
}

pub fn forwarded_headers(headers: &BTreeMap<String, String>) -> Vec<(String, String)> {
    let mut kept: Vec<(String, String)> = headers
        .iter()
        .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
        .filter(|(name, _)| {
            !DROPPED_REQUEST_HEADERS.contains(&name.as_str()) && !name.starts_with("cf-")
        })
        .collect();

    if !kept.iter().any(|(name, _)| name == "user-agent") {
        kept.push(("user-agent".into(), USER_AGENT.into()));
    }

    kept
}

pub fn same_origin(left: &Url, right: &Url) -> bool {
    left.origin() == right.origin()
}

fn percent_encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

fn asked(request: &Request) -> Result<Option<Asked>> {
    Ok(request
        .headers()
        .get(ASKED)?
        .and_then(|text| js_sys::decode_uri_component(&text).ok())
        .and_then(|text| serde_json::from_str(&String::from(text)).ok()))
}

async fn limited_body(response: &mut Response) -> Result<Option<Vec<u8>>> {
    let declared = response
        .headers()
        .get("content-length")?
        .and_then(|length| length.parse::<usize>().ok());

    if declared.is_some_and(|length| length > MAX_RESPONSE_BYTES) {
        return Ok(None);
    }

    let Ok(mut stream) = response.stream() else {
        return Ok(Some(Vec::new()));
    };
    let mut body = Vec::new();

    while let Some(chunk) = stream.try_next().await? {
        if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Ok(None);
        }

        body.extend_from_slice(&chunk);
    }

    Ok(Some(body))
}

async fn send(
    target: Url,
    method: Method,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
) -> Result<std::result::Result<(Url, Response), Response>> {
    let (mut target, mut method, mut headers, mut body) = (target, method, headers, body);

    for _ in 0..=MAX_REDIRECTS {
        let mut init = RequestInit::new();
        init.with_method(method.clone())
            .with_redirect(RequestRedirect::Manual)
            .with_headers(Headers::from_iter(headers.clone()));

        if !body.is_empty() && !matches!(method, Method::Get | Method::Head) {
            init.with_body(Some(JsValue::from(js_sys::Uint8Array::from(&body[..]))));
        }

        let response = Fetch::Request(Request::new_with_init(target.as_str(), &init)?)
            .send()
            .await?;
        let status = response.status_code();
        let location = response.headers().get("location")?;

        let Some(location) = location.filter(|_| (301..=308).contains(&status) && status != 304)
        else {
            return Ok(Ok((target, response)));
        };
        let Some(next) = target
            .join(&location)
            .ok()
            .and_then(|next| public_target(next.as_str()))
        else {
            return Ok(Err(error(
                "target_not_allowed",
                "The server redirected to an address the studio can't reach.",
                400,
            )?));
        };

        if !same_origin(&target, &next) {
            headers.retain(|(name, _)| name != "authorization" && name != "cookie");
        }

        if status == 303 || (matches!(method, Method::Post) && matches!(status, 301 | 302)) {
            method = Method::Get;
            body.clear();
            headers.retain(|(name, _)| name != "content-type");
        }

        target = next;
    }

    Ok(Err(error(
        "too_many_redirects",
        "The server redirected too many times.",
        502,
    )?))
}

async fn respond(mut request: Request, context: &RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    if !context
        .env
        .rate_limiter(LIMITER)?
        .limit(account.id)
        .await?
        .success
    {
        return error(
            "rate_limited",
            "The studio relays 120 requests a minute.",
            429,
        );
    }

    let Some(asked) = asked(&request)? else {
        return error("invalid_request", "Not a request to relay.", 400);
    };
    let Some(target) = public_target(&asked.url) else {
        return error(
            "target_not_allowed",
            "The studio relays to public https addresses only.",
            400,
        );
    };
    let body = request.bytes().await?;

    if body.len() > MAX_REQUEST_BYTES {
        return error(
            "request_too_large",
            "The request is larger than 1 MiB.",
            413,
        );
    }

    let method = match asked.method.to_ascii_uppercase().as_str() {
        "" | "GET" => Method::Get,
        "HEAD" => Method::Head,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "PATCH" => Method::Patch,
        "DELETE" => Method::Delete,
        "OPTIONS" => Method::Options,
        _ => return error("invalid_request", "Not a method the studio relays.", 400),
    };
    let sent = send(target, method, forwarded_headers(&asked.headers), body).await;
    let (url, mut response) = match sent {
        Ok(Ok(answer)) => answer,
        Ok(Err(refused)) => return Ok(refused),
        Err(_) => return error("unreachable", "The server could not be reached.", 502),
    };
    let headers = response
        .headers()
        .entries()
        .filter(|(name, _)| !DROPPED_RESPONSE_HEADERS.contains(&name.as_str()))
        .collect();
    let status = response.status_code();
    let Some(bytes) = limited_body(&mut response).await? else {
        return error(
            "response_too_large",
            "The answer is larger than 1 MiB.",
            502,
        );
    };
    let answered = serde_json::to_string(&Answered {
        status,
        url: url.into(),
        headers,
    })?;
    let mut reply = Response::from_bytes(bytes)?;
    reply
        .headers_mut()
        .set(ANSWERED, &percent_encoded(&answered))?;
    reply
        .headers_mut()
        .set("access-control-expose-headers", ANSWERED)?;
    reply.headers_mut().set("cache-control", "no-store")?;

    Ok(reply)
}

async fn handle(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return preflight(&request);
    }

    let response = respond(request.clone()?, &context).await?;

    cors(&request, response)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .post_async(ROUTE, handle)
        .options_async(ROUTE, handle)
}
