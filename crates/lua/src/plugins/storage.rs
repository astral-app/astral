use core::ffi::c_int;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::support::sqlite_api::{self as sqlite, Bound, Database};

pub const SAVED: c_int = 0;
pub const REMOVED: c_int = 1;
pub const UNAVAILABLE: c_int = 2;
pub const OVER_LIMIT: c_int = 3;
pub const FAILED: c_int = 4;

const COMPRESS_ABOVE: usize = 4096;
const COMPRESSION_LEVEL: i32 = 3;
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

pub fn encode(text: &str) -> Vec<u8> {
    if text.len() <= COMPRESS_ABOVE {
        return text.as_bytes().to_vec();
    }

    zstd::bulk::compress(text.as_bytes(), COMPRESSION_LEVEL)
        .ok()
        .filter(|compressed| compressed.len() < text.len())
        .unwrap_or_else(|| text.as_bytes().to_vec())
}

pub fn decode(stored: &[u8]) -> Option<Value> {
    if stored.starts_with(&ZSTD_MAGIC) {
        let text = zstd::stream::decode_all(stored).ok()?;
        return serde_json::from_slice(&text).ok();
    }

    serde_json::from_slice(stored).ok()
}

static CHANGES: AtomicU64 = AtomicU64::new(0);

/// How often any plugin's storage was written to since launch.
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// The database with how many bytes each plugin holds in it, added up once and then kept current.
struct Shelf {
    database: Database,
    used: HashMap<String, usize>,
}

impl Shelf {
    fn number(&self, query: &str, arguments: &[&[u8]]) -> usize {
        let mut statement = self.database.prepare(query, arguments);

        if statement.step() == sqlite::ROW {
            usize::try_from(statement.integer(0)).unwrap_or(0)
        } else {
            0
        }
    }

    fn used(&mut self, plugin: &str) -> usize {
        if let Some(used) = self.used.get(plugin) {
            return *used;
        }

        let used = self.number(
            "SELECT COALESCE(SUM(LENGTH(CAST(key AS BLOB)) + LENGTH(CAST(value AS BLOB))), 0) FROM storage WHERE plugin = ?",
            &[plugin.as_bytes()],
        );
        self.used.insert(plugin.to_owned(), used);

        used
    }

    fn used_by(&self, plugin: &str, key: &str) -> usize {
        self.number(
            "SELECT LENGTH(CAST(key AS BLOB)) + LENGTH(CAST(value AS BLOB)) FROM storage WHERE plugin = ? AND key = ?",
            &[plugin.as_bytes(), key.as_bytes()],
        )
    }

    fn used_except(&mut self, plugin: &str, key: &str) -> usize {
        self.used(plugin).saturating_sub(self.used_by(plugin, key))
    }

    /// Takes over a new total once the change behind it is saved, and adds it up again after a failed one.
    fn settle(&mut self, plugin: &str, used: usize, saved: bool) {
        if saved {
            self.used.insert(plugin.to_owned(), used);
        } else {
            self.used.remove(plugin);
        }
    }
}

pub struct Storage {
    shelf: Option<Mutex<Shelf>>,
    limit: usize,
}

impl Storage {
    pub fn open(path: &str, limit: usize) -> Storage {
        let shelf = Database::open(path, sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE | sqlite::OPEN_FULLMUTEX).map(|database| {
            database.write_ahead();
            database.execute(
                "CREATE TABLE IF NOT EXISTS storage (plugin TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (plugin, key))",
            );
            Mutex::new(Shelf { database, used: HashMap::new() })
        });

        Storage { shelf, limit }
    }

    fn with<T>(&self, fallback: T, work: impl FnOnce(&mut Shelf) -> T) -> T {
        match &self.shelf {
            Some(shelf) => work(
                &mut shelf
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()),
            ),
            None => fallback,
        }
    }

    pub fn used_by(&self, plugin: &str, key: &str) -> usize {
        self.with(0, |shelf| shelf.used_by(plugin, key))
    }

    pub fn available(&self) -> bool {
        self.shelf.is_some()
    }

    pub fn get(&self, plugin: &str, key: &str) -> Option<Value> {
        self.with(None, |shelf| {
            let mut statement = shelf.database.prepare(
                "SELECT value FROM storage WHERE plugin = ? AND key = ?",
                &[plugin.as_bytes(), key.as_bytes()],
            );

            if statement.step() != sqlite::ROW {
                return None;
            }

            decode(&statement.blob(0))
        })
    }

    pub fn set(&self, plugin: &str, key: &str, value: &Value) -> c_int {
        self.set_within(plugin, key, value, self.limit)
    }

    pub fn set_within(&self, plugin: &str, key: &str, value: &Value, limit: usize) -> c_int {
        if self.shelf.is_none() {
            return UNAVAILABLE;
        }

        if value.is_null() {
            return if self.remove(plugin, key) {
                REMOVED
            } else {
                FAILED
            };
        }

        CHANGES.fetch_add(1, Ordering::Relaxed);
        let text = value.to_string();
        let stored = encode(&text);

        let bound = if stored.len() == text.len() {
            Bound::Text(&stored)
        } else {
            Bound::Blob(&stored)
        };

        self.with(FAILED, |shelf| {
            let used = shelf.used_except(plugin, key) + key.len() + stored.len();

            if used > limit.min(self.limit) {
                return OVER_LIMIT;
            }

            let Ok(mut statement) = shelf.database.prepare_bound(
                "INSERT INTO storage (plugin, key, value) VALUES (?, ?, ?) ON CONFLICT (plugin, key) DO UPDATE SET value = excluded.value",
                &[Bound::Text(plugin.as_bytes()), Bound::Text(key.as_bytes()), bound],
            ) else {
                return FAILED;
            };

            let saved = statement.step() == sqlite::DONE;
            drop(statement);
            shelf.settle(plugin, used, saved);

            if saved { SAVED } else { FAILED }
        })
    }

    pub fn remove(&self, plugin: &str, key: &str) -> bool {
        CHANGES.fetch_add(1, Ordering::Relaxed);
        self.with(false, |shelf| {
            let used = shelf.used_except(plugin, key);
            let removed = shelf
                .database
                .prepare(
                    "DELETE FROM storage WHERE plugin = ? AND key = ?",
                    &[plugin.as_bytes(), key.as_bytes()],
                )
                .step()
                == sqlite::DONE;
            shelf.settle(plugin, used, removed);

            removed
        })
    }

    pub fn keys(&self, plugin: &str) -> Vec<String> {
        self.with(Vec::new(), |shelf| {
            let mut statement = shelf.database.prepare(
                "SELECT key FROM storage WHERE plugin = ? ORDER BY key",
                &[plugin.as_bytes()],
            );
            let mut keys = Vec::new();

            while statement.step() == sqlite::ROW {
                keys.push(String::from_utf8_lossy(&statement.text(0)).into_owned());
            }

            keys
        })
    }

    pub fn copy(&self, from: &str, to: &str) -> bool {
        self.with(false, |shelf| {
            shelf.used.remove(to);
            shelf
                .database
                .prepare(
                    "INSERT OR IGNORE INTO storage (plugin, key, value) SELECT ?, key, value FROM storage WHERE plugin = ?",
                    &[to.as_bytes(), from.as_bytes()],
                )
                .step()
                == sqlite::DONE
        })
    }

    pub fn used(&self, plugin: &str) -> usize {
        self.with(0, |shelf| shelf.used(plugin))
    }

    pub fn remove_all(&self, plugin: &str) -> bool {
        CHANGES.fetch_add(1, Ordering::Relaxed);
        self.with(false, |shelf| {
            let removed = shelf
                .database
                .prepare("DELETE FROM storage WHERE plugin = ?", &[plugin.as_bytes()])
                .step()
                == sqlite::DONE;
            shelf.settle(plugin, 0, removed);

            removed
        })
    }
}
