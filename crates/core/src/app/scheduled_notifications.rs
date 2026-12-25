use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

const FILE: &str = "scheduled-notifications.toml";
const LIMIT: usize = 64;

static FILES: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scheduled {
    pub id: i32,
    pub at_ms: i64,
    pub title: String,
    pub payload: String,
}

impl Scheduled {
    pub fn delay_ms(&self, now_ms: i64) -> i64 {
        (self.at_ms - now_ms).max(0)
    }

    pub fn taken_by(&self, dismissal: &super::notices::Dismissal) -> bool {
        let payload: serde_json::Value = serde_json::from_str(&self.payload).unwrap_or_default();
        let field = |key: &str| payload[key].as_str().unwrap_or_default();

        dismissal.covers(field("id"), field("group"))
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
        notifications.push(notification);
        notifications.sort_by_key(|notification| notification.at_ms);
        notifications.truncate(LIMIT);

        self.save(notifications)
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
