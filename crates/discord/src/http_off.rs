use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, MutexGuard, PoisonError, RwLock};

use serde_json::{Value, json};

const UNAVAILABLE: &str = "network requests are not built into this binary";

pub struct Host {
    pub start: fn(u64, &Value, bool),
    pub cancel: fn(u64),
    pub finish: fn(u64, &Value) -> Option<Value>,
    pub perform: fn(&Value) -> Value,
}

#[derive(Clone, Copy)]
struct Waiting {
    event: Option<fn(u64, &Value)>,
    complete: fn(u64, &Value),
}

static HOST: RwLock<Option<Host>> = RwLock::new(None);
static WAITING: Mutex<Option<HashMap<u64, Waiting>>> = Mutex::new(None);
static STARTED: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());

pub fn set_host(host: Host) {
    *HOST.write().unwrap_or_else(PoisonError::into_inner) = Some(host);
}

fn with_host<T>(work: impl FnOnce(&Host) -> T) -> Option<T> {
    HOST.read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .map(work)
}

fn waiting() -> MutexGuard<'static, Option<HashMap<u64, Waiting>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn started() -> MutexGuard<'static, Vec<(u64, Value)>> {
    STARTED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failure(url: &Value, error: &str) -> Value {
    json!({ "ok": false, "status": 0, "url": url, "headers": {}, "body": "", "error": error })
}

fn secure(options: &Value) -> bool {
    options["url"]
        .as_str()
        .is_some_and(astral_base::address::is_https)
}

fn with_form(mut options: Value) -> Result<Value, &'static str> {
    let Some(form) = options.get("form") else {
        return Ok(options);
    };

    let form = crate::multipart::from_options(form)?;
    let content_type = form.content_type.clone();
    let mut body = Vec::new();
    form.reader()
        .and_then(|mut reader| reader.read_to_end(&mut body))
        .map_err(|_| "the picked file is gone")?;

    if !options["headers"].is_object() {
        options["headers"] = json!({});
    }

    options["headers"]["content-type"] = json!(content_type);
    options["body_base64"] = json!(astral_base::base64::encode_base64(&body));

    if let Some(fields) = options.as_object_mut() {
        fields.remove("form");
    }

    Ok(options)
}

fn prepared(options: Value) -> Result<Value, Value> {
    let url = options["url"].clone();

    if !secure(&options) {
        return Err(failure(&url, "invalid https URL"));
    }

    with_form(options).map_err(|error| failure(&url, error))
}

pub fn cancel(request: u64) {
    started().retain(|(started, _)| *started != request);
    let known = waiting()
        .as_mut()
        .and_then(|waiting| waiting.remove(&request))
        .is_some();

    if known {
        with_host(|host| (host.cancel)(request));
    }
}

pub fn perform(options: &Value) -> Value {
    if let Some(answer) = crate::http_answer::stand_in(options) {
        return answer;
    }

    match prepared(options.clone()) {
        Ok(options) => with_host(|host| (host.perform)(&options))
            .unwrap_or_else(|| failure(&options["url"], UNAVAILABLE)),
        Err(failed) => failed,
    }
}

fn begin(request: u64, options: Value, streamed: bool, callbacks: Waiting) -> bool {
    if with_host(|_| ()).is_none() {
        return false;
    }

    waiting()
        .get_or_insert_with(HashMap::new)
        .insert(request, callbacks);

    if let Some(answer) = crate::http_answer::stand_in(&options) {
        astral_base::executor::spawn(move || completed(request, &answer));
        return true;
    }

    match prepared(options) {
        Ok(options) => {
            with_host(|host| (host.start)(request, &options, streamed));

            if !streamed {
                started().push((request, options));
            }
        }
        Err(failed) => astral_base::executor::spawn(move || completed(request, &failed)),
    }

    true
}

pub fn start(request: u64, options: Value, complete: fn(u64, &Value)) -> bool {
    begin(
        request,
        options,
        false,
        Waiting {
            event: None,
            complete,
        },
    )
}

pub fn stream(
    request: u64,
    options: Value,
    event: fn(u64, &Value),
    complete: fn(u64, &Value),
) -> bool {
    begin(
        request,
        options,
        true,
        Waiting {
            event: Some(event),
            complete,
        },
    )
}

pub fn finish_started() {
    let unfinished = std::mem::take(&mut *started());

    for (request, options) in unfinished {
        let known = waiting()
            .as_ref()
            .is_some_and(|waiting| waiting.contains_key(&request));

        if !known {
            continue;
        }

        match with_host(|host| (host.finish)(request, &options)).flatten() {
            Some(response) => completed(request, &response),
            None => started().push((request, options)),
        }
    }
}

pub fn completed(request: u64, response: &Value) {
    started().retain(|(started, _)| *started != request);
    let callbacks = waiting()
        .as_mut()
        .and_then(|waiting| waiting.remove(&request));

    if let Some(callbacks) = callbacks {
        (callbacks.complete)(request, response);
    }
}

pub fn streamed(request: u64, event: &Value) {
    let callbacks = waiting()
        .as_ref()
        .and_then(|waiting| waiting.get(&request).copied());

    if let Some(deliver) = callbacks.and_then(|callbacks| callbacks.event) {
        deliver(request, event);
    }
}

fn body_of(response: &Value) -> Vec<u8> {
    response["body_base64"]
        .as_str()
        .and_then(astral_base::base64::decode_base64)
        .unwrap_or_else(|| {
            response["body"]
                .as_str()
                .unwrap_or_default()
                .as_bytes()
                .to_vec()
        })
}

pub fn fetch(url: &str) -> (i32, Vec<u8>) {
    let response = perform(&json!({ "url": url, "method": "GET" }));
    let status = response["status"]
        .as_i64()
        .and_then(|status| i32::try_from(status).ok())
        .unwrap_or_default();

    (status, body_of(&response))
}

pub fn fetch_https(url: &str, limit: u64) -> Option<Vec<u8>> {
    let response = perform(&json!({ "url": url, "method": "GET" }));
    let body = body_of(&response);

    (response["ok"] == json!(true) && body.len() as u64 <= limit).then_some(body)
}

pub fn fetch_redirected(url: &str, limit: u64) -> Option<Vec<u8>> {
    fetch_https(url, limit)
}

pub fn fetch_range(url: &str, range: &std::ops::Range<u64>) -> Option<Vec<u8>> {
    let last = range.end.checked_sub(1)?;
    let response = perform(&json!({
        "url": url,
        "method": "GET",
        "headers": { "range": format!("bytes={}-{last}", range.start) },
    }));
    let body = body_of(&response);

    (response["ok"] == json!(true) && body.len() as u64 == range.end - range.start).then_some(body)
}
