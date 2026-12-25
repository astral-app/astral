use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::support::files::write_atomically;

const FILE: &str = "health.json";
const QUIET_FAILURES: u32 = 3;

/// When an addon source last loaded, and what has gone wrong since.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Health {
    pub loaded_at: i64,
    pub failures: u32,
    pub reason: String,
}

impl Health {
    pub fn read(folder: &Path) -> Health {
        std::fs::read(folder.join(FILE))
            .ok()
            .and_then(|contents| serde_json::from_slice(&contents).ok())
            .unwrap_or_default()
    }

    /// A single failure can be a short network drop, so only several in a row are worth telling.
    pub fn stopped_working(&self) -> bool {
        self.failures >= QUIET_FAILURES
    }

    fn write(&self, folder: &Path) {
        let _ = std::fs::create_dir_all(folder);

        if let Ok(contents) = serde_json::to_vec(self) {
            write_atomically(&folder.join(FILE), &contents);
        }
    }
}

pub fn loaded(folder: &Path, now: i64) {
    Health {
        loaded_at: now,
        ..Health::default()
    }
    .write(folder);
}

pub fn failed(folder: &Path, reason: &str) {
    let known = Health::read(folder);
    Health {
        failures: known.failures.saturating_add(1),
        reason: reason.to_owned(),
        ..known
    }
    .write(folder);
}
