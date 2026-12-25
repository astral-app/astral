use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

use serde_json::{Value, json};

use super::kept_answers;

const CACHED_ENTRIES: usize = 64;
const CACHED_BYTES: usize = 4 << 20;
const CACHED_BODY: usize = 256 << 10;
const NOT_MODIFIED: u64 = 304;
const OK: u64 = 200;

const DEFAULT_TIMEOUT_MS: u64 = 15_000;

/// What a request asks for, and how many milliseconds it may take.
type FlightKey = (String, u64);

struct Flight {
    leader: u64,
    followers: Vec<u64>,
    revalidated: Option<Value>,
    options: Value,
}

struct Validated {
    etag: Option<String>,
    last_modified: Option<String>,
    response: Value,
    bytes: usize,
}

pub struct SharedGets {
    flights: BTreeMap<FlightKey, Flight>,
    keys: BTreeMap<u64, FlightKey>,
    validated: BTreeMap<String, Validated>,
    order: VecDeque<String>,
    bytes: usize,
}

static SHARED: Mutex<SharedGets> = Mutex::new(SharedGets::new());

fn shared() -> MutexGuard<'static, SharedGets> {
    SHARED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn canonical(value: &Value) -> String {
    match value {
        Value::Object(entries) => {
            let sorted: BTreeMap<String, String> = entries
                .iter()
                .map(|(name, value)| (name.to_ascii_lowercase(), canonical(value)))
                .collect();

            format!("{sorted:?}")
        }
        other => other.to_string(),
    }
}

fn shareable(options: &Value) -> bool {
    options.get("method").and_then(Value::as_str) == Some("GET")
        && ["body", "body_base64", "form"]
            .iter()
            .all(|field| options.get(field).is_none())
}

pub fn key_of(options: &Value) -> Option<String> {
    if !shareable(options) {
        return None;
    }

    let mut identity = options.as_object()?.clone();
    identity.remove("timeout_ms");

    Some(canonical(&Value::Object(identity)))
}

pub fn timeout_of(options: &Value) -> u64 {
    options
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_TIMEOUT_MS)
}

fn header<'a>(headers: Option<&'a Value>, wanted: &str) -> Option<&'a str> {
    headers?
        .as_object()?
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
        .and_then(|(_, value)| value.as_str())
}

fn sets_validator(options: &Value) -> bool {
    let headers = options.get("headers");

    header(headers, "if-none-match").is_some() || header(headers, "if-modified-since").is_some()
}

fn with_validators(options: &Value, validated: &Validated) -> Value {
    let mut sent = options.clone();

    if !sent.get("headers").is_some_and(Value::is_object) {
        sent["headers"] = json!({});
    }

    if let Some(etag) = &validated.etag {
        sent["headers"]["If-None-Match"] = json!(etag);
    }

    if let Some(modified) = &validated.last_modified {
        sent["headers"]["If-Modified-Since"] = json!(modified);
    }

    sent
}

pub fn start(request: u64, options: &Value) -> Option<Value> {
    shared().start(request, options)
}

pub fn leave(request: u64) -> bool {
    shared().leave(request)
}

pub fn expire(request: u64) -> bool {
    shared().expire(request)
}

pub fn finish(request: u64, result: &Value) -> (Option<Value>, Vec<u64>) {
    shared().finish(request, result)
}

impl Default for SharedGets {
    fn default() -> Self {
        Self::new()
    }
}

impl SharedGets {
    pub const fn new() -> Self {
        Self {
            flights: BTreeMap::new(),
            keys: BTreeMap::new(),
            validated: BTreeMap::new(),
            order: VecDeque::new(),
            bytes: 0,
        }
    }

    pub fn start(&mut self, request: u64, options: &Value) -> Option<Value> {
        let Some(key) = key_of(options) else {
            return Some(options.clone());
        };

        let timeout = timeout_of(options);
        let shared = self;

        if let Some((joined, flight)) = shared
            .flights
            .range_mut((key.clone(), timeout)..=(key.clone(), u64::MAX))
            .next()
        {
            flight.followers.push(request);
            shared.keys.insert(request, joined.clone());
            return None;
        }

        if !shared.validated.contains_key(&key)
            && let Some(kept) = kept_answers::read(&key).as_ref().and_then(validated_from)
        {
            shared.remember(key.clone(), kept);
        }

        let validated = shared
            .validated
            .get(&key)
            .filter(|_| !sets_validator(options));
        let sent = validated.map_or_else(
            || options.clone(),
            |validated| with_validators(options, validated),
        );

        let flight = Flight {
            leader: request,
            followers: Vec::new(),
            revalidated: validated.map(|validated| validated.response.clone()),
            options: options.clone(),
        };

        shared.flights.insert((key.clone(), timeout), flight);
        shared.keys.insert(request, (key, timeout));

        Some(sent)
    }

    /// Whether a request that shares another's answer was still waiting; it no longer does.
    pub fn expire(&mut self, request: u64) -> bool {
        let is_waiting = self
            .keys
            .get(&request)
            .and_then(|key| self.flights.get(key))
            .is_some_and(|flight| flight.followers.contains(&request));

        if is_waiting {
            self.leave(request);
        }

        is_waiting
    }

    pub fn leave(&mut self, request: u64) -> bool {
        let shared = self;

        let Some(key) = shared.keys.get(&request).cloned() else {
            return true;
        };

        let Some(flight) = shared.flights.get_mut(&key) else {
            shared.keys.remove(&request);
            return true;
        };

        if flight.leader != request {
            flight.followers.retain(|follower| *follower != request);
            shared.keys.remove(&request);
            return false;
        }

        if !flight.followers.is_empty() {
            return false;
        }

        shared.flights.remove(&key);
        shared.keys.remove(&request);

        true
    }
}

fn status_of(result: &Value) -> u64 {
    result.get("status").and_then(Value::as_u64).unwrap_or(0)
}

fn body_bytes(result: &Value) -> usize {
    ["body", "body_base64"]
        .iter()
        .filter_map(|field| result.get(field).and_then(Value::as_str))
        .map(str::len)
        .sum()
}

fn validated_from(result: &Value) -> Option<Validated> {
    let headers = result.get("headers");

    if header(headers, "cache-control")
        .is_some_and(|control| control.to_ascii_lowercase().contains("no-store"))
    {
        return None;
    }

    let etag = header(headers, "etag").map(str::to_owned);
    let last_modified = header(headers, "last-modified").map(str::to_owned);
    let bytes = body_bytes(result);

    if (etag.is_none() && last_modified.is_none()) || bytes > CACHED_BODY {
        return None;
    }

    Some(Validated {
        etag,
        last_modified,
        response: result.clone(),
        bytes,
    })
}

impl SharedGets {
    fn forget(&mut self, key: &str) {
        if let Some(old) = self.validated.remove(key) {
            self.bytes -= old.bytes;
            self.order.retain(|kept| kept != key);
        }
    }

    fn remember(&mut self, key: String, validated: Validated) {
        self.forget(&key);
        self.bytes += validated.bytes;
        self.order.push_back(key.clone());
        self.validated.insert(key, validated);

        while self.validated.len() > CACHED_ENTRIES || self.bytes > CACHED_BYTES {
            let Some(oldest) = self.order.front().cloned() else {
                break;
            };

            self.forget(&oldest);
        }
    }

    fn settle(&mut self, key: &str, result: &Value, flight: Flight) -> Option<Value> {
        match status_of(result) {
            NOT_MODIFIED => flight.revalidated,
            OK => {
                match validated_from(result) {
                    Some(validated) => {
                        if kept_answers::may_keep(&flight.options, result) {
                            kept_answers::remember(key, result);
                        }

                        self.remember(key.to_owned(), validated);
                    }
                    None => {
                        kept_answers::forget(key);
                        self.forget(key);
                    }
                }

                None
            }
            _ => None,
        }
    }
}

impl SharedGets {
    pub fn finish(&mut self, request: u64, result: &Value) -> (Option<Value>, Vec<u64>) {
        let shared = self;

        let Some(key) = shared.keys.get(&request).cloned() else {
            return (None, vec![request]);
        };

        if shared
            .flights
            .get(&key)
            .is_none_or(|flight| flight.leader != request)
        {
            return (None, vec![request]);
        }

        let Some(flight) = shared.flights.remove(&key) else {
            return (None, vec![request]);
        };

        let mut recipients = vec![flight.leader];
        recipients.extend(&flight.followers);

        for recipient in &recipients {
            shared.keys.remove(recipient);
        }

        (shared.settle(&key.0, result, flight), recipients)
    }
}
