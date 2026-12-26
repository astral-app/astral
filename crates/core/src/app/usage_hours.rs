use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::cloud::{self, account, api};
use crate::support::executor;

const SAMPLE_EVERY: Duration = Duration::from_secs(60);
const IDLE_AFTER_SECONDS: u64 = 300;
const CHECK_IN_MINUTES: u64 = 15;
const SECONDS_PER_MINUTE: u64 = 60;
const MOST_KEPT_MINUTES: u64 = 24 * 60;
const MOST_KEPT_ACCOUNTS: usize = 8;
const FILE: &str = "uncounted-hours.toml";
const CHECK_IN_PATH: &str = "/v1/usage";

static HIDDEN: AtomicBool = AtomicBool::new(true);
static TICKING: AtomicBool = AtomicBool::new(false);
static UNCOUNTED: Mutex<Option<Uncounted>> = Mutex::new(None);
static COUNTED_UNTIL: Mutex<Option<Instant>> = Mutex::new(None);
static STANDING: Mutex<Option<Value>> = Mutex::new(None);

/// Seconds in Discord that astral's service has not heard of yet, by account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uncounted(BTreeMap<String, u64>);

impl Uncounted {
    /// Adds time for an account, and forgets the one with the least time once too many wait.
    pub fn add(&mut self, account: &str, seconds: u64) {
        let kept = self.0.entry(account.to_owned()).or_default();
        *kept = (*kept + seconds).min(MOST_KEPT_MINUTES * SECONDS_PER_MINUTE);

        while self.0.len() > MOST_KEPT_ACCOUNTS {
            let least = self
                .0
                .iter()
                .filter(|(other, _)| *other != account)
                .min_by_key(|(_, seconds)| **seconds)
                .map(|(other, _)| other.clone());

            if let Some(least) = least {
                self.0.remove(&least);
            }
        }
    }

    pub fn seconds(&self, account: &str) -> u64 {
        self.0.get(account).copied().unwrap_or(0)
    }

    /// Takes an account's whole minutes and keeps the seconds that are left.
    pub fn take_minutes(&mut self, account: &str) -> u64 {
        let Some(seconds) = self.0.get_mut(account) else {
            return 0;
        };
        let minutes = *seconds / SECONDS_PER_MINUTE;
        *seconds %= SECONDS_PER_MINUTE;

        minutes
    }

    pub fn read(file: &Path) -> Self {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn write(&self, file: &Path) -> bool {
        toml::to_string(self)
            .is_ok_and(|text| crate::support::files::write_atomically(file, text.as_bytes()))
    }
}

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

fn file() -> Option<PathBuf> {
    super::state::app().map(|current| Path::new(&current.state).join(FILE))
}

fn with_uncounted<T>(work: impl FnOnce(&mut Uncounted) -> T) -> T {
    let mut uncounted = UNCOUNTED.lock().unwrap_or_else(PoisonError::into_inner);
    let uncounted = uncounted.get_or_insert_with(|| {
        file().map_or_else(Uncounted::default, |file| Uncounted::read(&file))
    });

    work(uncounted)
}

fn save() {
    let Some(file) = file() else {
        return;
    };

    if !with_uncounted(|uncounted| uncounted.write(&file)) {
        super::host::log(&format!("Failed to write {}", file.display()));
    }
}

fn in_use() -> bool {
    crate::wire::rewrite::seconds_since_batch() <= IDLE_AFTER_SECONDS
}

fn send(account: String, minutes: u64) {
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
                with_uncounted(|uncounted| {
                    uncounted.add(&account, minutes * SECONDS_PER_MINUTE);
                });
                save();
            }
        }
    });
}

/// Adds the time since the last count, and says how much of the account's time is waiting.
fn count() -> Option<(String, u64)> {
    let since = COUNTED_UNTIL
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .replace(Instant::now())?
        .elapsed()
        .as_secs();
    let account = account::current().filter(|_| cloud::counts_hours())?.id;
    let used = if in_use() { since } else { 0 };

    Some(with_uncounted(|uncounted| {
        uncounted.add(&account, used);
        let minutes = uncounted.seconds(&account) / SECONDS_PER_MINUTE;
        (account, minutes)
    }))
}

fn send_waiting(account: String) {
    let minutes = with_uncounted(|uncounted| uncounted.take_minutes(&account));
    send(account, minutes);
}

fn tick() {
    if HIDDEN.load(Ordering::Acquire) {
        TICKING.store(false, Ordering::Release);
        return;
    }

    if let Some((account, _)) = count().filter(|(_, minutes)| *minutes >= CHECK_IN_MINUTES) {
        send_waiting(account);
    }

    executor::after(SAMPLE_EVERY, tick);
}

pub fn forget_uncounted() {
    if !cloud::counts_hours() {
        with_uncounted(|uncounted| *uncounted = Uncounted::default());
        save();
    }
}

pub fn shown() {
    HIDDEN.store(false, Ordering::Release);
    *COUNTED_UNTIL.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
    fetch_standing();

    if !TICKING.swap(true, Ordering::AcqRel) {
        executor::after(SAMPLE_EVERY, tick);
    }
}

pub fn hidden() {
    if HIDDEN.swap(true, Ordering::AcqRel) {
        return;
    }

    let counted = count();
    *COUNTED_UNTIL.lock().unwrap_or_else(PoisonError::into_inner) = None;

    if let Some((account, _)) = counted {
        send_waiting(account);
        save();
    }
}
