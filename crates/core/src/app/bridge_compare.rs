//! Compares what passes Phoenix's message bridge with what astral's network hooks see, without changing either. It
//! answers whether the bridge alone would be enough. No header, body, name or id is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value, json};

use crate::support::address::{host_of, path_of};
use crate::wire::{host_log, host_names};

pub const SETTING: &str = "compare-network";
const REQUEST: &str = "Networking.request";
const REPLY: &str = "@http";
const SOCKET: &str = "WebSocket.";
const SOCKET_EVENT: &str = "@ws";
const CALL: u8 = 1;
const EVENT: u8 = 3;
const MAX_ENDPOINTS: usize = 500;
const MAX_SHAPES: usize = 20;
const LONGEST_PART: usize = 40;
const UNKNOWN: u8 = 0;
const OFF: u8 = 1;
const ON: u8 = 2;

static STATE: AtomicU8 = AtomicU8::new(UNKNOWN);
static SEEN: Mutex<Option<Comparison>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Bridge,
    Hooks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Request,
    Reply,
    GatewayIn,
    GatewayOut,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Request => "requests",
            Kind::Reply => "replies",
            Kind::GatewayIn => "gatewayIn",
            Kind::GatewayOut => "gatewayOut",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    bridge: u64,
    hooks: u64,
}

#[derive(Debug, Default)]
pub struct Comparison {
    counts: BTreeMap<(Kind, String), Count>,
    left_out: u64,
    shapes: BTreeMap<String, BTreeSet<String>>,
}

fn is_private(part: &str) -> bool {
    part.len() > LONGEST_PART
        || part.contains(['%', '@', ':'])
        || part.bytes().any(|byte| byte.is_ascii_digit()) && !is_version(part)
}

fn is_version(part: &str) -> bool {
    part.strip_prefix('v')
        .is_some_and(|number| number.len() <= 2 && number.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Which endpoint a request goes to, without ids, tokens, names in the path or its query.
pub fn endpoint(method: &str, url: &str) -> String {
    let path = path_of(url);
    let parts: Vec<&str> = path
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .split('/')
        .map(|part| if is_private(part) { "*" } else { part })
        .collect();

    format!("{method} {}{}", host_of(url), parts.join("/"))
}

/// What kinds of values something holds, and never the values.
fn shape(value: &Value) -> Value {
    match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| (name.clone(), shape(value)))
            .collect::<Map<_, _>>()
            .into(),
        Value::Array(items) => json!([items.first().map_or(Value::Null, shape), items.len()]),
        Value::String(_) => json!("text"),
        Value::Number(_) => json!("number"),
        Value::Bool(_) => json!("flag"),
        Value::Null => Value::Null,
    }
}

impl Comparison {
    pub fn note(&mut self, side: Side, kind: Kind, what: String) {
        let key = (kind, what);

        if self.counts.len() >= MAX_ENDPOINTS && !self.counts.contains_key(&key) {
            self.left_out += 1;
            return;
        }

        let count = self.counts.entry(key).or_default();

        match side {
            Side::Bridge => count.bridge += 1,
            Side::Hooks => count.hooks += 1,
        }
    }

    pub fn note_shape(&mut self, name: &str, value: &Value) {
        let shapes = self.shapes.entry(name.to_owned()).or_default();

        if shapes.len() < MAX_SHAPES {
            shapes.insert(shape(value).to_string());
        }
    }

    pub fn report(&self) -> Value {
        let mut report = Map::new();

        for ((kind, what), count) in &self.counts {
            let entry = report
                .entry(kind.name())
                .or_insert_with(|| json!({"bridge": 0, "hooks": 0, "different": []}));
            entry["bridge"] = json!(entry["bridge"].as_u64().unwrap_or_default() + count.bridge);
            entry["hooks"] = json!(entry["hooks"].as_u64().unwrap_or_default() + count.hooks);

            if count.bridge != count.hooks
                && let Some(different) = entry["different"].as_array_mut()
            {
                different.push(json!({"what": what, "bridge": count.bridge, "hooks": count.hooks}));
            }
        }

        report.insert("leftOut".into(), json!(self.left_out));
        report.insert("shapes".into(), json!(self.shapes));

        Value::Object(report)
    }
}

/// Whether the comparison runs. Someone turned it on through a paired computer; it is off everywhere else.
pub fn is_on() -> bool {
    match STATE.load(Ordering::Relaxed) {
        ON => true,
        OFF => false,
        _ => read_setting(),
    }
}

fn read_setting() -> bool {
    let Some(current) = super::app() else {
        return false;
    };

    let on = current.flag("astral", SETTING, false);
    STATE.store(if on { ON } else { OFF }, Ordering::Relaxed);

    on
}

pub fn set_on(on: bool) {
    if let Some(current) = super::app() {
        current.set("astral", SETTING, json!(on));
    }

    STATE.store(if on { ON } else { OFF }, Ordering::Relaxed);
    *SEEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

pub fn report() -> Value {
    let mut report = SEEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_default()
        .report();
    report["on"] = json!(is_on());

    report
}

fn with(note: impl FnOnce(&mut Comparison)) {
    note(
        SEEN.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_default(),
    );
}

pub fn hook_request(method: &str, url: &str) {
    if is_on() {
        with(|seen| seen.note(Side::Hooks, Kind::Request, endpoint(method, url)));
    }
}

pub fn hook_reply() {
    if is_on() {
        with(|seen| seen.note(Side::Hooks, Kind::Reply, REPLY.to_owned()));
    }
}

pub fn hook_gateway(kind: Kind) {
    if is_on() {
        with(|seen| seen.note(Side::Hooks, kind, "gateway".to_owned()));
    }
}

fn number_at(frame: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(frame.get(at..at + 2)?.try_into().ok()?))
}

fn socket_call(number: u16) -> Option<String> {
    host_names::matching(SOCKET)
        .into_iter()
        .find(|(name, known)| *known == number && name.starts_with(SOCKET))
        .map(|(name, _)| name)
}

/// A call Phoenix makes into the phone.
pub fn bridge_call(frame: &[u8]) {
    if !is_on() || frame.first() != Some(&CALL) {
        return;
    }

    let Some(number) = number_at(frame, 4) else {
        return;
    };

    if host_names::number(REQUEST) == Some(number) {
        let what = crate::network::host_requests::parse(frame).map_or_else(
            || "a request astral can't read".to_owned(),
            |request| endpoint(&request.method, &request.url),
        );
        with(|seen| seen.note(Side::Bridge, Kind::Request, what));
        return;
    }

    if let Some(name) = socket_call(number) {
        let what = if name.starts_with("WebSocket.send") {
            "gateway".to_owned()
        } else {
            name
        };

        with(|seen| seen.note(Side::Bridge, Kind::GatewayOut, what));
    }
}

/// An event the phone sends to Phoenix.
pub fn bridge_event(frame: &[u8]) {
    if !is_on() || frame.first() != Some(&EVENT) {
        return;
    }

    let number = number_at(frame, 4);

    let (name, kind, what) = if number.is_some() && number == host_names::number(REPLY) {
        (REPLY, Kind::Reply, REPLY)
    } else if number.is_some() && number == host_names::number(SOCKET_EVENT) {
        (SOCKET_EVENT, Kind::GatewayIn, "gateway")
    } else {
        return;
    };

    let heard = host_log::event_arguments(frame);
    with(|seen| {
        seen.note(Side::Bridge, kind, what.to_owned());

        if let Some(heard) = &heard {
            seen.note_shape(name, &heard.arguments);
        }
    });
}
