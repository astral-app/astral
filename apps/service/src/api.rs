use serde::Serialize;
use worker::{Date, Request, Response, Result};

const ALLOWED_ORIGINS: [&str; 2] = ["https://astral.llc", "https://www.astral.llc"];

pub fn now_ms() -> i64 {
    Date::now().as_millis() as i64
}

/// The answer to a request the service refuses.
#[derive(Serialize)]
pub struct Failure<'a> {
    pub code: &'a str,
    pub message: &'a str,
}

pub fn error(code: &str, message: &str, status: u16) -> Result<Response> {
    Ok(Response::from_json(&Failure { code, message })?.with_status(status))
}

pub fn ok<T: Serialize>(value: &T) -> Result<Response> {
    Response::from_json(value)
}

pub fn origin_allowed(origin: &str) -> bool {
    ALLOWED_ORIGINS.contains(&origin)
        || origin.starts_with("http://localhost:")
        || origin.starts_with("http://127.0.0.1:")
}

pub fn cors(request: &Request, mut response: Response) -> Result<Response> {
    let origin = request.headers().get("origin")?.unwrap_or_default();

    if origin_allowed(&origin) {
        let headers = response.headers_mut();
        headers.set("access-control-allow-origin", &origin)?;
        headers.set(
            "access-control-allow-methods",
            "GET, POST, PUT, DELETE, OPTIONS",
        )?;
        headers.set(
            "access-control-allow-headers",
            "authorization, content-type, x-relay-request",
        )?;
        headers.set("access-control-max-age", "86400")?;
        headers.set("vary", "origin")?;
    }

    Ok(response)
}

/// Lets every website read an answer that is the same for everyone.
pub fn public(mut response: Response) -> Result<Response> {
    response
        .headers_mut()
        .set("access-control-allow-origin", "*")?;

    Ok(response)
}

pub fn preflight(request: &Request) -> Result<Response> {
    cors(request, Response::empty()?.with_status(204))
}

pub fn bearer_token(request: &Request) -> Result<Option<String>> {
    Ok(request
        .headers()
        .get("authorization")?
        .and_then(|value| value.strip_prefix("Bearer ").map(str::to_owned))
        .filter(|token| !token.is_empty() && token.len() <= 256))
}

pub fn hex_sha256(text: &str) -> String {
    use sha2::{Digest, Sha256};

    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::getrandom(&mut buffer).expect("the runtime provides randomness");

    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}
