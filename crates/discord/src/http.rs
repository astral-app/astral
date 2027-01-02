use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use astral_base::address::is_https;
use serde_json::{Map, Value, json};

use crate::http_answer::{DEFAULT_TIMEOUT_MS, MAX_RESPONSE_BYTES, failure};

const MAX_FETCH_BYTES: u64 = 32 << 20;
const FETCH_TIMEOUT_MS: u64 = 20_000;
const CONNECTIONS_KEPT: usize = 8;
const IDLE_KEPT: Duration = Duration::from_secs(60);
const DOWNLOAD_TIMEOUT_MS: u64 = 60_000;
const MAX_REDIRECTS: usize = 3;
const MAX_HEADERS: usize = 64;
const MAX_HEADER_VALUE: usize = 8_192;
const MAX_STREAM_BYTES: usize = 16 << 20;
const MAX_STREAM_MS: u64 = 10 * 60 * 1000;

static CANCELLED: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

static AGENTS: Mutex<Option<HashMap<(bool, Duration), ureq::Agent>>> = Mutex::new(None);

fn with_fallback_dns(config: ureq::config::Config) -> ureq::Agent {
    ureq::Agent::with_parts(
        config,
        ureq::unversioned::transport::DefaultConnector::new(),
        crate::resolver::FallbackResolver::default(),
    )
}

fn pooled(streaming: bool, timeout: Duration, build: fn(Duration) -> ureq::Agent) -> ureq::Agent {
    AGENTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .entry((streaming, timeout))
        .or_insert_with(|| build(timeout))
        .clone()
}

fn build_agent(timeout: Duration) -> ureq::Agent {
    with_fallback_dns(
        ureq::Agent::config_builder()
            .tls_config(crate::ring_tls::ring_tls())
            .timeout_global(Some(timeout))
            .max_redirects(0)
            .max_idle_connections_per_host(CONNECTIONS_KEPT)
            .max_idle_age(IDLE_KEPT)
            .http_status_as_error(false)
            .user_agent("astral")
            .build(),
    )
}

fn agent(timeout: Duration) -> ureq::Agent {
    pooled(false, timeout, build_agent)
}

fn shared_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

    AGENT.get_or_init(|| build_agent(Duration::from_millis(FETCH_TIMEOUT_MS)))
}

fn with_cancelled<T>(work: impl FnOnce(&mut HashSet<u64>) -> T) -> T {
    let mut guard = CANCELLED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    work(guard.get_or_insert_with(HashSet::new))
}

pub fn cancel(request: u64) {
    with_cancelled(|cancelled| cancelled.insert(request));
}

fn content_encoding(response: &ureq::http::Response<ureq::Body>) -> String {
    response
        .headers()
        .get("content-encoding")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

fn read_body(
    response: &mut ureq::http::Response<ureq::Body>,
    limit: u64,
) -> Result<(Vec<u8>, bool), String> {
    let encoding = content_encoding(response);

    if !crate::content_encoding::decodes(&encoding) {
        return Err(format!("unsupported content encoding {encoding}"));
    }

    let mut raw = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_end(&mut raw)
        .map_err(|error| error.to_string())?;

    if raw.len() as u64 > limit {
        return Ok((Vec::new(), true));
    }

    crate::content_encoding::decode(&encoding, &raw, limit)
}

fn headers_value<'a>(pairs: impl Iterator<Item = (&'a str, &'a str)>) -> Value {
    let mut headers: HashMap<String, String> = HashMap::new();

    for (name, value) in pairs.take(MAX_HEADERS) {
        headers
            .entry(name.to_ascii_lowercase())
            .and_modify(|joined| {
                joined.push_str(", ");
                joined.push_str(value);
            })
            .or_insert_with(|| value.to_owned());
    }

    if headers.remove("content-encoding").is_some() {
        headers.remove("content-length");
    }

    let map: Map<String, Value> = headers
        .into_iter()
        .map(|(name, mut value)| {
            value.truncate(MAX_HEADER_VALUE);
            (name, Value::String(value))
        })
        .collect();

    Value::Object(map)
}

fn response_headers(response: &ureq::http::Response<ureq::Body>) -> Value {
    headers_value(
        response
            .headers()
            .iter()
            .map(|(name, value)| (name.as_str(), value.to_str().unwrap_or_default())),
    )
}

struct Prepared {
    url: String,
    timeout: Duration,
    request: ureq::http::Request<Vec<u8>>,
    form: Option<crate::multipart::Form>,
}

fn prepare(options: &Value, extra_headers: &[(&str, &str)]) -> Result<Prepared, Value> {
    let url = options
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if !is_https(url) {
        return Err(failure(url, "invalid https URL"));
    }

    let method = options
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET");
    let timeout = options
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_TIMEOUT_MS);

    let Ok(method) = ureq::http::Method::from_bytes(method.as_bytes()) else {
        return Err(failure(url, "unsupported method"));
    };

    let mut request = ureq::http::Request::builder().method(method).uri(url);
    let mut has_content_type = false;
    let mut named = HashSet::new();

    if let Some(headers) = options.get("headers").and_then(Value::as_object) {
        for (name, value) in headers {
            if let Some(value) = value.as_str() {
                has_content_type |= name.eq_ignore_ascii_case("content-type");
                named.insert(name.to_ascii_lowercase());
                request = request.header(name, value);
            }
        }
    }

    for (name, value) in extra_headers {
        if !named.contains(*name) {
            request = request.header(*name, *value);
        }
    }

    let form = match options.get("form") {
        Some(form) => {
            Some(crate::multipart::from_options(form).map_err(|error| failure(url, error))?)
        }
        None => None,
    };

    if let Some(form) = &form {
        request = request
            .header("content-type", form.content_type.as_str())
            .header("content-length", form.length.to_string());
    }

    let body = options
        .get("body_base64")
        .and_then(Value::as_str)
        .and_then(astral_base::base64::decode_base64)
        .or_else(|| {
            options
                .get("body")
                .and_then(Value::as_str)
                .map(|body| body.as_bytes().to_vec())
        });

    if body.is_some() && form.is_none() && !has_content_type {
        request = request.header("content-type", "application/octet-stream");
    }

    let Ok(request) = request.body(body.unwrap_or_default()) else {
        return Err(failure(url, "invalid request"));
    };

    Ok(Prepared {
        url: url.to_owned(),
        timeout: Duration::from_millis(timeout),
        request,
        form,
    })
}

fn send(
    timeout: Duration,
    request: ureq::http::Request<Vec<u8>>,
    form: Option<crate::multipart::Form>,
) -> Result<ureq::http::Response<ureq::Body>, String> {
    let Some(form) = form else {
        return agent(timeout)
            .run(request)
            .map_err(|error| request_failed(&error));
    };

    let reader = form
        .reader()
        .map_err(|_| "the picked file is gone".to_owned())?;
    let request = request.map(|_| ureq::SendBody::from_owned_reader(reader));

    agent(timeout)
        .run(request)
        .map_err(|error| request_failed(&error))
}

fn request_failed(error: &ureq::Error) -> String {
    format!("request failed: {error}")
}

fn result_value(
    url: &str,
    status: u16,
    headers: &Value,
    read: (Vec<u8>, bool),
    protocol: &str,
) -> Value {
    let (body, too_large) = read;

    crate::http_answer::shaped(url, status, headers, body, too_large, protocol)
}

fn retriable(method: &ureq::http::Method) -> bool {
    matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS")
}

fn over_http3(
    url: &str,
    request: &ureq::http::Request<Vec<u8>>,
    timeout: Duration,
) -> Option<Value> {
    let host = request.uri().host()?;

    if !retriable(request.method()) || !crate::http3::preferred(host) {
        return None;
    }

    let response = crate::http3::send(request, timeout, MAX_RESPONSE_BYTES).ok()?;
    let encoding = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-encoding"))
        .map(|(_, value)| value.as_str())
        .unwrap_or_default();

    let read = if response.too_large {
        (Vec::new(), true)
    } else {
        crate::content_encoding::decode(encoding, &response.body, MAX_RESPONSE_BYTES).ok()?
    };

    let headers = headers_value(
        response
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    );

    Some(result_value(url, response.status, &headers, read, "h3"))
}

fn learn_alt_svc(request_host: Option<&str>, response: &ureq::http::Response<ureq::Body>) {
    let alt_svc = response
        .headers()
        .get("alt-svc")
        .and_then(|value| value.to_str().ok());

    if let (Some(host), Some(alt_svc)) = (request_host, alt_svc) {
        crate::http3::remember(host, alt_svc);
    }
}

pub fn perform(options: &Value) -> Value {
    if let Some(answer) = crate::http_answer::stand_in(options) {
        return answer;
    }

    let Prepared {
        url,
        timeout,
        request,
        form,
    } = match prepare(
        options,
        &[("accept-encoding", crate::content_encoding::ACCEPTED)],
    ) {
        Ok(prepared) => prepared,
        Err(failed) => return failed,
    };

    let url = url.as_str();

    if form.is_none()
        && let Some(result) = over_http3(url, &request, timeout)
    {
        return result;
    }

    let host = request.uri().host().map(str::to_owned);

    let mut response = match send(timeout, request, form) {
        Ok(response) => response,
        Err(error) => return failure(url, &error),
    };

    learn_alt_svc(host.as_deref(), &response);
    let status = response.status().as_u16();
    let headers = response_headers(&response);

    match read_body(&mut response, MAX_RESPONSE_BYTES) {
        Ok(read) => result_value(url, status, &headers, read, "http/1.1"),
        Err(_) => failure(url, "request failed"),
    }
}

pub fn start(request: u64, options: Value, complete: fn(u64, &Value)) -> bool {
    with_cancelled(|cancelled| cancelled.remove(&request));

    std::thread::Builder::new()
        .name("astral-http".into())
        .spawn(move || {
            astral_base::thread_priority::lower_current(
                astral_base::thread_priority::Priority::Utility,
            );
            let result = perform(&options);

            if !with_cancelled(|cancelled| cancelled.remove(&request)) {
                complete(request, &result);
            }
        })
        .is_ok()
}

fn build_stream_agent(timeout: Duration) -> ureq::Agent {
    with_fallback_dns(
        ureq::Agent::config_builder()
            .tls_config(crate::ring_tls::ring_tls())
            .timeout_connect(Some(timeout))
            .timeout_recv_response(Some(timeout))
            .timeout_recv_body(Some(Duration::from_millis(MAX_STREAM_MS)))
            .max_redirects(0)
            .http_status_as_error(false)
            .user_agent("astral")
            .build(),
    )
}

fn stream_agent(timeout: Duration) -> ureq::Agent {
    pooled(true, timeout, build_stream_agent)
}

fn cancelled(request: u64) -> bool {
    with_cancelled(|cancelled| cancelled.contains(&request))
}

fn read_events(
    request: u64,
    response: &mut ureq::http::Response<ureq::Body>,
    event: fn(u64, &Value),
) -> Result<(), &'static str> {
    let mut reader = response.body_mut().as_reader();
    let mut parser = crate::event_stream::Parser::default();
    let mut chunk = vec![0; 16 << 10];
    let mut received = 0;

    loop {
        let read = reader.read(&mut chunk).map_err(|_| "stream interrupted")?;

        if read == 0 || cancelled(request) {
            return Ok(());
        }

        received += read;

        if received > MAX_STREAM_BYTES {
            return Err("stream exceeds 16 MiB");
        }

        let events = parser
            .feed(&chunk[..read])
            .map_err(|_| "stream line exceeds 1 MiB")?;

        for parsed in events {
            if cancelled(request) {
                return Ok(());
            }

            event(request, &parsed.to_json());
        }
    }
}

fn run_stream(request: u64, options: &Value, event: fn(u64, &Value)) -> Value {
    let Prepared {
        url,
        timeout,
        request: prepared,
        ..
    } = match prepare(options, &[("accept", "text/event-stream")]) {
        Ok(prepared) => prepared,
        Err(failed) => return failed,
    };

    let mut response = match stream_agent(timeout).run(prepared) {
        Ok(response) => response,
        Err(error) => return failure(&url, &request_failed(&error)),
    };

    let status = response.status().as_u16();
    let headers = response_headers(&response);
    let mut result =
        json!({ "status": status, "ok": false, "url": url, "headers": headers, "body": "" });

    if !(200..300).contains(&status) {
        if let Ok((body, _)) = read_body(&mut response, MAX_RESPONSE_BYTES) {
            result["body"] = json!(String::from_utf8_lossy(&body));
        }

        return result;
    }

    match read_events(request, &mut response, event) {
        Ok(()) => result["ok"] = json!(true),
        Err(error) => result["error"] = json!(error),
    }

    result
}

pub fn stream(
    request: u64,
    options: Value,
    event: fn(u64, &Value),
    complete: fn(u64, &Value),
) -> bool {
    with_cancelled(|cancelled| cancelled.remove(&request));

    std::thread::Builder::new()
        .name("astral-stream".into())
        .spawn(move || {
            astral_base::thread_priority::lower_current(
                astral_base::thread_priority::Priority::Utility,
            );
            let result = run_stream(request, &options, event);

            if !with_cancelled(|cancelled| cancelled.remove(&request)) {
                complete(request, &result);
            }
        })
        .is_ok()
}

pub fn fetch_https(url: &str, limit: u64) -> Option<Vec<u8>> {
    if !is_https(url) {
        return None;
    }

    let mut response = shared_agent()
        .get(url)
        .header("accept-encoding", crate::content_encoding::ACCEPTED)
        .call()
        .ok()?;

    match read_body(&mut response, limit) {
        Ok((body, false)) if response.status().is_success() => Some(body),
        _ => None,
    }
}

fn followed(url: &str, range: Option<&str>) -> Option<ureq::http::Response<ureq::Body>> {
    let mut target = url.to_owned();

    for _ in 0..=MAX_REDIRECTS {
        if !is_https(&target) {
            return None;
        }

        let mut request = agent(Duration::from_millis(DOWNLOAD_TIMEOUT_MS))
            .get(&target)
            .header("accept-encoding", "identity");

        if let Some(range) = range {
            request = request.header("range", range);
        }

        let response = request.call().ok()?;

        if !response.status().is_redirection() {
            return Some(response);
        }

        target = response
            .headers()
            .get("location")?
            .to_str()
            .ok()?
            .to_owned();
    }

    None
}

pub fn fetch_redirected(url: &str, limit: u64) -> Option<Vec<u8>> {
    let mut response = followed(url, None)?;

    match read_body(&mut response, limit) {
        Ok((body, false)) if response.status().is_success() => Some(body),
        _ => None,
    }
}

pub fn fetch_range(url: &str, range: &std::ops::Range<u64>) -> Option<Vec<u8>> {
    let last = range.end.checked_sub(1)?;
    let mut response = followed(url, Some(&format!("bytes={}-{last}", range.start)))?;

    if response.status() != ureq::http::StatusCode::PARTIAL_CONTENT {
        return None;
    }

    let length = range.end - range.start;

    match read_body(&mut response, length) {
        Ok((body, false)) if body.len() as u64 == length => Some(body),
        _ => None,
    }
}

pub fn fetch(url: &str) -> (i32, Vec<u8>) {
    let Ok(mut response) = shared_agent()
        .get(url)
        .header("accept-encoding", crate::content_encoding::ACCEPTED)
        .call()
    else {
        return (0, Vec::new());
    };

    let status = i32::from(response.status().as_u16());

    match read_body(&mut response, MAX_FETCH_BYTES) {
        Ok((body, false)) => (status, body),
        _ => (0, Vec::new()),
    }
}
