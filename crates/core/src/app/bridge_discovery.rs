use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::host::{Request, request};

const BROWSE_SECONDS: u64 = 60;
const MINIMUM_CODE: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub bridge: String,
    pub fallback: String,
}

static FOUND: Mutex<Vec<Found>> = Mutex::new(Vec::new());
static BROWSING_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

pub fn browse() {
    let mut since = BROWSING_SINCE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if since.is_some_and(|started| started.elapsed() < Duration::from_secs(BROWSE_SECONDS)) {
        return;
    }

    if request(Request::BrowseBridges {
        seconds: BROWSE_SECONDS,
    })
    .supported()
    {
        *since = Some(Instant::now());
    }
}

pub fn set_found(mut found: Vec<Found>) -> bool {
    found.sort_by(|left, right| left.name.cmp(&right.name));
    found.dedup();
    let mut current = FOUND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if *current == found {
        return false;
    }

    *current = found;
    true
}

pub fn found() -> Vec<Found> {
    FOUND
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub fn normalized_code(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

pub fn pair_with(found: &Found, code: &str) -> Option<String> {
    let token = normalized_code(code);

    if token.len() < MINIMUM_CODE {
        return None;
    }

    let pairing = super::dev_relay::parse_bridge(&found.bridge, &found.fallback, &token)?;
    let address = format!("{}:{}", pairing.host, pairing.port);
    super::dev_relay::pair(pairing);

    Some(address)
}
