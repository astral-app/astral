use core::ffi::{c_char, c_int};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::support::bridge::{AstralRustString, bytes};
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

pub struct Storage {
    database: Option<Mutex<Database>>,
    limit: usize,
}

impl Storage {
    pub fn open(path: &str, limit: usize) -> Storage {
        let database = Database::open(path, sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE | sqlite::OPEN_FULLMUTEX).map(|database| {
            database.execute(
                "PRAGMA journal_mode=WAL;CREATE TABLE IF NOT EXISTS storage (plugin TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (plugin, key))",
            );
            Mutex::new(database)
        });

        Storage { database, limit }
    }

    fn with<T>(&self, fallback: T, work: impl FnOnce(&Database) -> T) -> T {
        match &self.database {
            Some(database) => work(
                &database
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()),
            ),
            None => fallback,
        }
    }

    pub fn available(&self) -> bool {
        self.database.is_some()
    }

    pub fn get(&self, plugin: &str, key: &str) -> Option<Value> {
        self.with(None, |database| {
            let mut statement = database.prepare(
                "SELECT value FROM storage WHERE plugin = ? AND key = ?",
                &[plugin.as_bytes(), key.as_bytes()],
            );

            if statement.step() != sqlite::ROW {
                return None;
            }

            decode(&statement.blob(0))
        })
    }

    fn bytes_except(database: &Database, plugin: &str, key: &str) -> usize {
        let mut statement = database.prepare(
            "SELECT COALESCE(SUM(LENGTH(CAST(key AS BLOB)) + LENGTH(CAST(value AS BLOB))), 0) FROM storage WHERE plugin = ? AND key != ?",
            &[plugin.as_bytes(), key.as_bytes()],
        );

        if statement.step() == sqlite::ROW {
            statement.integer(0).max(0) as usize
        } else {
            0
        }
    }

    pub fn set(&self, plugin: &str, key: &str, value: &Value) -> c_int {
        self.set_within(plugin, key, value, self.limit)
    }

    pub fn set_within(&self, plugin: &str, key: &str, value: &Value, limit: usize) -> c_int {
        if self.database.is_none() {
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

        self.with(FAILED, |database| {
            if Self::bytes_except(database, plugin, key) + key.len() + stored.len()
                > limit.min(self.limit)
            {
                return OVER_LIMIT;
            }

            let Ok(mut statement) = database.prepare_bound(
                "INSERT INTO storage (plugin, key, value) VALUES (?, ?, ?) ON CONFLICT (plugin, key) DO UPDATE SET value = excluded.value",
                &[Bound::Text(plugin.as_bytes()), Bound::Text(key.as_bytes()), bound],
            ) else {
                return FAILED;
            };
            if statement.step() == sqlite::DONE { SAVED } else { FAILED }
        })
    }

    pub fn remove(&self, plugin: &str, key: &str) -> bool {
        CHANGES.fetch_add(1, Ordering::Relaxed);
        self.with(false, |database| {
            database
                .prepare(
                    "DELETE FROM storage WHERE plugin = ? AND key = ?",
                    &[plugin.as_bytes(), key.as_bytes()],
                )
                .step()
                == sqlite::DONE
        })
    }

    pub fn keys(&self, plugin: &str) -> Vec<String> {
        self.with(Vec::new(), |database| {
            let mut statement = database.prepare(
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
        self.with(false, |database| {
            database
                .prepare(
                    "INSERT OR IGNORE INTO storage (plugin, key, value) SELECT ?, key, value FROM storage WHERE plugin = ?",
                    &[to.as_bytes(), from.as_bytes()],
                )
                .step()
                == sqlite::DONE
        })
    }

    pub fn used(&self, plugin: &str) -> usize {
        self.with(0, |database| Self::bytes_except(database, plugin, ""))
    }

    pub fn remove_all(&self, plugin: &str) -> bool {
        CHANGES.fetch_add(1, Ordering::Relaxed);
        self.with(false, |database| {
            database
                .prepare("DELETE FROM storage WHERE plugin = ?", &[plugin.as_bytes()])
                .step()
                == sqlite::DONE
        })
    }
}

fn text(data: *const c_char, length: usize) -> String {
    String::from_utf8_lossy(bytes(data, length)).into_owned()
}

fn storage<'a>(handle: *const Storage) -> Option<&'a Storage> {
    unsafe { handle.as_ref() }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_open(
    path: *const c_char,
    length: usize,
    limit: usize,
) -> *mut Storage {
    Box::into_raw(Box::new(Storage::open(&text(path, length), limit)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_close(handle: *mut Storage) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_available(handle: *const Storage) -> c_int {
    c_int::from(storage(handle).is_some_and(Storage::available))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_get(
    handle: *const Storage,
    plugin: *const c_char,
    plugin_length: usize,
    key: *const c_char,
    key_length: usize,
) -> AstralRustString {
    match storage(handle)
        .and_then(|storage| storage.get(&text(plugin, plugin_length), &text(key, key_length)))
    {
        Some(value) => AstralRustString::new(value.to_string().into_bytes()),
        None => AstralRustString {
            bytes: core::ptr::null_mut(),
            length: 0,
        },
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_set(
    handle: *const Storage,
    plugin: *const c_char,
    plugin_length: usize,
    key: *const c_char,
    key_length: usize,
    value: *const c_char,
    value_length: usize,
) -> c_int {
    let Some(storage) = storage(handle) else {
        return UNAVAILABLE;
    };

    let value: Value = serde_json::from_slice(bytes(value, value_length)).unwrap_or(Value::Null);

    storage.set(&text(plugin, plugin_length), &text(key, key_length), &value)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_remove(
    handle: *const Storage,
    plugin: *const c_char,
    plugin_length: usize,
    key: *const c_char,
    key_length: usize,
) -> c_int {
    c_int::from(storage(handle).is_some_and(|storage| {
        storage.remove(&text(plugin, plugin_length), &text(key, key_length))
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_keys(
    handle: *const Storage,
    plugin: *const c_char,
    plugin_length: usize,
) -> AstralRustString {
    let keys = storage(handle)
        .map(|storage| storage.keys(&text(plugin, plugin_length)))
        .unwrap_or_default();

    AstralRustString::list(&keys.into_iter().map(String::into_bytes).collect::<Vec<_>>())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_plugin_storage_remove_all(
    handle: *const Storage,
    plugin: *const c_char,
    plugin_length: usize,
) -> c_int {
    c_int::from(
        storage(handle).is_some_and(|storage| storage.remove_all(&text(plugin, plugin_length))),
    )
}
