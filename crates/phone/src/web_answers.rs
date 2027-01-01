//! Answers a test plans for an addon's web requests. A request waits until its answer's time has come.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const OK: u16 = 200;
const OK_STATUSES: std::ops::Range<u16> = 200..300;
const LATEST: &str = "a planned answer";

#[cfg(not(target_os = "wasi"))]
const LOOK_AGAIN: std::time::Duration = std::time::Duration::from_millis(20);

/// What a server answers to requests for one address.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WebReply {
    pub url: String,
    #[serde(default = "ok")]
    pub status: u16,
    #[serde(default)]
    pub body: String,
}

fn ok() -> u16 {
    OK
}

impl WebReply {
    fn response(&self) -> Value {
        json!({
            "status": self.status,
            "ok": OK_STATUSES.contains(&self.status),
            "url": self.url,
            "headers": {},
            "body": self.body,
        })
    }
}

#[derive(Default)]
struct Planned {
    replies: Vec<WebReply>,
    given: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    /// No test answers this address.
    Nothing,
    /// Its answer comes later in the test.
    Later,
    Now(Value),
}

static PLANNED: Mutex<BTreeMap<String, Planned>> = Mutex::new(BTreeMap::new());

fn planned() -> MutexGuard<'static, BTreeMap<String, Planned>> {
    PLANNED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Forgets every plan and remembers `replies`, in the order they will come.
pub fn plan(replies: impl IntoIterator<Item = WebReply>) {
    let mut planned = planned();
    planned.clear();

    for reply in replies {
        planned
            .entry(reply.url.clone())
            .or_default()
            .replies
            .push(reply);
    }
}

/// Lets the next planned answer of `url` come. Answers false when none is left.
pub fn arrive(url: &str) -> bool {
    let mut planned = planned();

    let Some(address) = planned
        .get_mut(url)
        .filter(|address| address.given < address.replies.len())
    else {
        return false;
    };

    address.given += 1;

    true
}

pub fn find(options: &Value) -> Known {
    let planned = planned();

    match options["url"].as_str().and_then(|url| planned.get(url)) {
        None => Known::Nothing,
        Some(address) if address.given == 0 => Known::Later,
        Some(address) => Known::Now(address.replies[address.given - 1].response()),
    }
}

/// The first answer of an address, for a request that can't wait for its time.
pub fn at_once(options: &Value) -> Option<Value> {
    planned()
        .get(options["url"].as_str()?)?
        .replies
        .first()
        .map(WebReply::response)
}

/// Waits for the planned answer of a request that runs on a thread of its own.
#[cfg(not(target_os = "wasi"))]
pub fn waited(options: &Value) -> Option<Value> {
    loop {
        match find(options) {
            Known::Nothing => return None,
            Known::Now(response) => return Some(response),
            Known::Later => std::thread::sleep(LOOK_AGAIN),
        }
    }
}

#[cfg(target_os = "wasi")]
pub fn waited(options: &Value) -> Option<Value> {
    at_once(options)
}

pub(crate) fn missing(url: &str) -> String {
    format!("{LATEST} for {url} is not there")
}
