use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use super::notices::{Dismissal, Notice};

const FILE: &str = "scheduled-notifications.toml";
/// How many notifications may wait. Android arms two alarms for each, and allows an app 500.
pub const LIMIT: usize = 200;

const FNV_OFFSET: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;

static FILES: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Waiting")]
pub struct Scheduled {
    pub id: i32,
    pub at_ms: i64,
    pub armed: bool,
    pub notice: Notice,
}

/// A waiting notification as its file holds it. Up to 0.69 that was a title and a JSON text.
#[derive(Deserialize)]
struct Waiting {
    id: i32,
    at_ms: i64,
    #[serde(default)]
    armed: bool,
    #[serde(default)]
    notice: Notice,
    #[serde(default)]
    title: String,
    payload: Option<String>,
}

impl From<Waiting> for Scheduled {
    fn from(waiting: Waiting) -> Self {
        let notice = waiting
            .payload
            .and_then(|payload| serde_json::from_str::<Notice>(&payload).ok())
            .map_or(waiting.notice, |notice| Notice {
                title: waiting.title,
                ..notice
            });

        Self {
            id: waiting.id,
            at_ms: waiting.at_ms,
            armed: waiting.armed,
            notice,
        }
    }
}

/// The number a named notification goes by, the same after every launch.
pub fn named_id(name: &str) -> i32 {
    let hash = name.bytes().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(FNV_PRIME)
    });

    i32::try_from(hash & i32::MAX.unsigned_abs()).unwrap_or_default()
}

/// What to do with the waiting notifications on a system that only takes in a few at a time.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Turn {
    /// Those that came due before the system ever got them.
    pub overdue: Vec<Scheduled>,
    /// The next ones, which the system should hold.
    pub next: Vec<Scheduled>,
    /// Those further away, which the system should not hold yet.
    pub later: Vec<Scheduled>,
}

/// Whether another notification may wait, or one with this name already does.
pub fn has_room(name: &str) -> bool {
    super::state::app().is_none_or(|current| {
        let waiting = Schedule::in_directory(Path::new(&current.state)).all();

        waiting.len() < LIMIT || (!name.is_empty() && waiting.iter().any(|one| one.name() == name))
    })
}

impl Scheduled {
    pub fn name(&self) -> &str {
        &self.notice.id
    }

    pub fn delay_ms(&self, now_ms: i64) -> i64 {
        (self.at_ms - now_ms).max(0)
    }

    pub fn taken_by(&self, dismissal: &Dismissal) -> bool {
        dismissal.covers(&self.notice.id, &self.notice.group)
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    notifications: Vec<Scheduled>,
}

pub struct Schedule {
    path: PathBuf,
}

impl Schedule {
    pub fn in_directory(state: &Path) -> Self {
        Self {
            path: state.join(FILE),
        }
    }

    pub fn all(&self) -> Vec<Scheduled> {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| toml::from_str::<Stored>(&text).ok())
            .unwrap_or_default()
            .notifications
    }

    fn save(&self, notifications: Vec<Scheduled>) -> bool {
        toml::to_string(&Stored { notifications })
            .is_ok_and(|text| crate::support::files::write_atomically(&self.path, text.as_bytes()))
    }

    pub fn add(&self, notification: Scheduled) -> bool {
        let _held = FILES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut notifications = self.all();
        notifications.retain(|other| other.id != notification.id);

        if notifications.len() >= LIMIT {
            return false;
        }

        notifications.push(notification);
        notifications.sort_by_key(|notification| notification.at_ms);

        self.save(notifications)
    }

    /// Drops what the system has shown by now, and hands it the next `most` that wait.
    pub fn turn(&self, now_ms: i64, most: usize) -> Turn {
        let _held = FILES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let stored = self.all();
        let (due, mut waiting): (Vec<_>, Vec<_>) = stored
            .iter()
            .cloned()
            .partition(|notification| notification.at_ms <= now_ms);
        let overdue = due
            .into_iter()
            .filter(|notification| !notification.armed)
            .collect();

        for (index, notification) in waiting.iter_mut().enumerate() {
            notification.armed = index < most;
        }

        if waiting != stored && !self.save(waiting.clone()) {
            super::host::log(&format!("Failed to write {}", self.path.display()));
        }

        let later = waiting.split_off(waiting.len().min(most));

        Turn {
            overdue,
            next: waiting,
            later,
        }
    }

    pub fn take(&self, id: i32) -> Option<Scheduled> {
        let _held = FILES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut notifications = self.all();
        let index = notifications
            .iter()
            .position(|notification| notification.id == id)?;
        let taken = notifications.remove(index);

        if !self.save(notifications) {
            super::host::log(&format!("Failed to write {}", self.path.display()));
        }

        Some(taken)
    }
}
