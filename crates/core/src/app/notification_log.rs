use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const CAPACITY: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Toast,
    Notification,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub seconds: i64,
    pub kind: Kind,
    pub title: String,
    pub body: String,
}

static ENTRIES: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0))
}

pub fn record(kind: Kind, title: &str, body: &str) {
    if title.is_empty() && body.is_empty() {
        return;
    }

    let mut entries = ENTRIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if entries.len() == CAPACITY {
        entries.pop_front();
    }

    entries.push_back(Entry {
        seconds: now(),
        kind,
        title: title.to_owned(),
        body: body.to_owned(),
    });
}

pub fn newest_first() -> Vec<Entry> {
    ENTRIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .rev()
        .cloned()
        .collect()
}

pub fn clear() {
    ENTRIES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}
