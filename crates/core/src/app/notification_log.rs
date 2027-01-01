use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const CAPACITY: usize = 100;
const FILE: &str = "notification-log.toml";
const SAVED_AFTER: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Toast,
    Notification,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub seconds: i64,
    pub kind: Kind,
    pub title: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
}

impl Entry {
    fn is_for(&self, account: Option<&str>) -> bool {
        self.account.is_none() || account.is_none() || self.account.as_deref() == account
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    entries: VecDeque<Entry>,
}

/// The entries of this launch and those read from the file, once it was read.
struct Log {
    entries: VecDeque<Entry>,
    file: Option<PathBuf>,
}

static LOG: Mutex<Log> = Mutex::new(Log {
    entries: VecDeque::new(),
    file: None,
});

static SAVING: AtomicBool = AtomicBool::new(false);

fn state_file() -> Option<PathBuf> {
    super::state::app().map(|current| Path::new(&current.state).join(FILE))
}

pub fn read(file: &Path) -> VecDeque<Entry> {
    crate::support::files::read_saved::<Stored>(file).entries
}

pub fn write(file: &Path, entries: &VecDeque<Entry>) -> bool {
    toml::to_string(&Stored {
        entries: entries.clone(),
    })
    .is_ok_and(|text| crate::support::files::write_atomically(file, text.as_bytes()))
}

fn trim(entries: &mut VecDeque<Entry>) {
    let extra = entries.len().saturating_sub(CAPACITY);
    entries.drain(..extra);
}

fn log() -> MutexGuard<'static, Log> {
    let mut log = LOG.lock().unwrap_or_else(PoisonError::into_inner);
    let file = state_file();

    if let Some(file) = file.filter(|file| log.file.as_ref() != Some(file)) {
        let mut entries = read(&file);
        entries.append(&mut log.entries);
        trim(&mut entries);
        log.entries = entries;
        log.file = Some(file);
    }

    log
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

/// Writes what is not on disk yet, such as when Discord leaves the screen.
pub fn save() {
    if !SAVING.swap(false, Ordering::AcqRel) {
        return;
    }

    let log = log();

    if let Some(file) = &log.file
        && !write(file, &log.entries)
    {
        super::host::log(&format!("Failed to write {}", file.display()));
    }
}

pub fn record(kind: Kind, title: &str, body: &str) {
    if title.is_empty() && body.is_empty() {
        return;
    }

    let account = crate::discord::cache::current_user();

    {
        let entries = &mut log().entries;
        entries.push_back(Entry {
            seconds: now(),
            kind,
            title: title.to_owned(),
            body: body.to_owned(),
            account,
        });
        trim(entries);
    }

    if !SAVING.swap(true, Ordering::AcqRel) {
        crate::support::executor::after(SAVED_AFTER, save);
    }
}

pub fn newest_first() -> Vec<Entry> {
    let account = crate::discord::cache::current_user();

    log()
        .entries
        .iter()
        .rev()
        .filter(|entry| entry.is_for(account.as_deref()))
        .cloned()
        .collect()
}

pub fn clear() {
    let account = crate::discord::cache::current_user();
    let mut log = log();
    log.entries
        .retain(|entry| !entry.is_for(account.as_deref()));

    let Some(file) = &log.file else {
        return;
    };

    if log.entries.is_empty() {
        crate::support::files::remove(file);
    } else if !write(file, &log.entries) {
        super::host::log(&format!("Failed to write {}", file.display()));
    }
}
