use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Deserialize;
use serde_json::json;

const COUNTS_URL: &str = "https://api.astral.llc/v1/addons/installs?for=marketplace";
const COUNT_URL_PREFIX: &str = "https://api.astral.llc/v1/addons/";
const MAX_COUNTS_BYTES: u64 = 512 * 1024;
const THOUSAND: u64 = 1_000;
const MILLION: u64 = 1_000_000;

#[derive(Deserialize)]
struct Counted {
    installs: u64,
}

static COUNTS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

fn counts() -> std::sync::MutexGuard<'static, BTreeMap<String, u64>> {
    COUNTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub fn installs(identifier: &str) -> u64 {
    counts().get(identifier).copied().unwrap_or(0)
}

pub fn remember(fetched: BTreeMap<String, u64>) {
    *counts() = fetched;
}

pub fn refresh(done: impl FnOnce() + Send + 'static) {
    crate::support::executor::spawn(move || {
        let fetched = crate::network::http::fetch_https(COUNTS_URL, MAX_COUNTS_BYTES)
            .and_then(|body| serde_json::from_slice::<BTreeMap<String, u64>>(&body).ok());

        if let Some(fetched) = fetched {
            remember(fetched);
            done();
        }
    });
}

pub fn count(identifier: &str) {
    let identifier = identifier.to_owned();
    crate::support::executor::spawn(move || {
        let reply = crate::network::http::perform(&json!({
            "url": format!("{COUNT_URL_PREFIX}{identifier}/installs"),
            "method": "POST",
        }));
        let counted = reply["body"]
            .as_str()
            .and_then(|body| serde_json::from_str::<Counted>(body).ok());

        if let Some(counted) = counted {
            counts().insert(identifier, counted.installs);
        }
    });
}

fn with_unit(count: u64, size: u64, suffix: char) -> String {
    let tenths = count * 10 / size;

    if tenths.is_multiple_of(10) {
        format!("{}{suffix}", tenths / 10)
    } else {
        format!("{}.{}{suffix}", tenths / 10, tenths % 10)
    }
}

pub fn short(count: u64) -> String {
    if count >= MILLION {
        with_unit(count, MILLION, 'M')
    } else if count >= THOUSAND {
        with_unit(count, THOUSAND, 'K')
    } else {
        count.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::short;

    #[test]
    fn counts_abbreviate_like_the_marketplace_cards() {
        assert_eq!(short(0), "0");
        assert_eq!(short(999), "999");
        assert_eq!(short(1_000), "1K");
        assert_eq!(short(1_234), "1.2K");
        assert_eq!(short(12_999), "12.9K");
        assert_eq!(short(2_500_000), "2.5M");
    }
}
