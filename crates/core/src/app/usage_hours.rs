use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::cloud::{self, account, api};
use crate::support::executor;

const SAMPLE_EVERY: Duration = Duration::from_secs(60);
const IDLE_AFTER_SECONDS: u64 = 300;
const CHECK_IN_MINUTES: u64 = 15;
const CHECK_IN_PATH: &str = "/v1/usage";

static HIDDEN: AtomicBool = AtomicBool::new(true);
static TICKING: AtomicBool = AtomicBool::new(false);
static PENDING_MINUTES: Mutex<u64> = Mutex::new(0);
static STANDING: Mutex<Option<Value>> = Mutex::new(None);

pub struct RankLine {
    pub rank: Option<String>,
    pub hours: u64,
    pub next: Option<(String, u64)>,
}

fn with_standing<T>(work: impl FnOnce(&mut Option<Value>) -> T) -> T {
    work(
        &mut STANDING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn remember(standing: Value) {
    with_standing(|held| *held = Some(standing));
}

fn rank_name(standing: &Value, key: &str) -> Option<String> {
    standing[key]["name"].as_str().map(str::to_owned)
}

pub fn rank_line() -> Option<RankLine> {
    with_standing(|held| {
        let standing = held.as_ref()?;
        let next = rank_name(standing, "next").zip(standing["next"]["hours"].as_u64());

        Some(RankLine {
            rank: rank_name(standing, "rank"),
            hours: standing["hours"].as_u64().unwrap_or(0),
            next,
        })
    })
}

fn fetch_standing() {
    if account::current().is_none() || with_standing(|held| held.is_some()) {
        return;
    }

    executor::spawn(|| {
        if let Ok(standing) = api::authenticated("GET", CHECK_IN_PATH, None) {
            remember(standing);
        }
    });
}

fn with_pending<T>(work: impl FnOnce(&mut u64) -> T) -> T {
    work(
        &mut PENDING_MINUTES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn in_use() -> bool {
    crate::wire::rewrite::seconds_since_batch() <= IDLE_AFTER_SECONDS
}

fn take_pending() -> u64 {
    with_pending(core::mem::take)
}

fn keep_unsent(minutes: u64) {
    with_pending(|pending| *pending = (*pending + minutes).min(CHECK_IN_MINUTES));
}

fn send(minutes: u64) {
    if minutes == 0 {
        return;
    }

    executor::spawn(move || {
        match api::authenticated("POST", CHECK_IN_PATH, Some(&json!({ "minutes": minutes }))) {
            Ok(standing) => remember(standing),
            Err(error) if error.status == 0 && error.code == "client" => {}
            Err(error) => {
                super::developer_log(&format!(
                    "Failed to check in {minutes} minutes of use: {}",
                    error.message
                ));
                keep_unsent(minutes);
            }
        }
    });
}

fn count_minute() {
    if account::current().is_none() || !cloud::counts_hours() || !in_use() {
        return;
    }

    let due = with_pending(|pending| {
        *pending += 1;
        *pending >= CHECK_IN_MINUTES
    });

    if due {
        send(take_pending());
    }
}

fn tick() {
    if HIDDEN.load(Ordering::Acquire) {
        TICKING.store(false, Ordering::Release);
        return;
    }

    count_minute();
    executor::after(SAMPLE_EVERY, tick);
}

pub fn forget_uncounted() {
    if !cloud::counts_hours() {
        take_pending();
    }
}

pub fn shown() {
    HIDDEN.store(false, Ordering::Release);
    fetch_standing();

    if !TICKING.swap(true, Ordering::AcqRel) {
        executor::after(SAMPLE_EVERY, tick);
    }
}

pub fn hidden() {
    HIDDEN.store(true, Ordering::Release);
    send(take_pending());
}
