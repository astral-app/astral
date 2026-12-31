use core::ffi::c_int;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use astral_pluto_vm::marks::Marks;
use serde::{Deserialize, Serialize};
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

const COPIED_PLACES: [Place; 3] = [Place::Storage, Place::StorageKey, Place::Setting];

/// Everything a plugin keeps in the key-value store, with the marks of that and of its settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Contents {
    values: Vec<(String, Value)>,
    marks: Vec<(i64, String, u8)>,
}

fn is_copied(place: i64) -> bool {
    COPIED_PLACES.iter().any(|copied| *copied as i64 == place)
}

static CHANGES: AtomicU64 = AtomicU64::new(0);

/// How often any plugin's storage was written to since launch.
pub fn changes() -> u64 {
    CHANGES.load(Ordering::Relaxed)
}

/// Where a plugin keeps something whose marks are remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Storage = 0,
    StorageKey = 1,
    Setting = 2,
    File = 3,
    Table = 4,
}

type PluginMarks = HashMap<(i64, String), Marks>;

fn saved_marks(database: &Database) -> HashMap<String, PluginMarks> {
    let mut statement =
        database.prepare("SELECT plugin, place, name, marks FROM private_marks", &[]);
    let mut found: HashMap<String, PluginMarks> = HashMap::new();
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();

    while statement.step() == sqlite::ROW {
        let marks = Marks::from_bits(u8::try_from(statement.integer(3)).unwrap_or(0));
        found
            .entry(text(statement.text(0)))
            .or_default()
            .insert((statement.integer(1), text(statement.text(2))), marks);
    }

    found
}

/// The database with how many bytes each plugin holds in it, added up once and then kept current.
struct Shelf {
    database: Database,
    used: HashMap<String, usize>,
    marks: HashMap<String, PluginMarks>,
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

    fn values(&self, plugin: &str) -> Option<Vec<(String, Value)>> {
        let mut statement = self.database.prepare(
            "SELECT key, value FROM storage WHERE plugin = ? ORDER BY key",
            &[plugin.as_bytes()],
        );
        let mut values = Vec::new();

        while statement.step() == sqlite::ROW {
            let key = String::from_utf8(statement.text(0)).ok()?;
            values.push((key, decode(&statement.blob(1))?));
        }

        Some(values)
    }

    fn copied_marks(&self, plugin: &str) -> Vec<(i64, String, u8)> {
        let mut marks: Vec<_> = self
            .marks
            .get(plugin)
            .into_iter()
            .flatten()
            .filter(|((place, _), _)| is_copied(*place))
            .map(|((place, name), marks)| (*place, name.clone(), marks.bits()))
            .collect();
        marks.sort();

        marks
    }

    fn write(&self, query: &str, bound: &[Bound<'_>]) -> bool {
        self.database
            .prepare_bound(query, bound)
            .is_ok_and(|mut statement| statement.step() == sqlite::DONE)
    }

    fn write_contents(&self, plugin: &str, contents: &Contents) -> bool {
        let owner = || Bound::Text(plugin.as_bytes());
        let cleared = self.write("DELETE FROM storage WHERE plugin = ?", &[owner()])
            && COPIED_PLACES.iter().all(|place| {
                self.write(
                    "DELETE FROM private_marks WHERE plugin = ? AND place = ?",
                    &[owner(), Bound::Integer(*place as i64)],
                )
            });

        cleared
            && contents.values.iter().all(|(key, value)| {
                let text = value.to_string();
                let stored = encode(&text);

                let value = if stored.len() == text.len() {
                    Bound::Text(&stored)
                } else {
                    Bound::Blob(&stored)
                };

                self.write(
                    "INSERT INTO storage (plugin, key, value) VALUES (?, ?, ?)",
                    &[owner(), Bound::Text(key.as_bytes()), value],
                )
            })
            && contents.marks.iter().all(|(place, name, marks)| {
                self.write(
                    "INSERT INTO private_marks (plugin, place, name, marks) VALUES (?, ?, ?, ?)",
                    &[
                        owner(),
                        Bound::Integer(*place),
                        Bound::Text(name.as_bytes()),
                        Bound::Integer(i64::from(*marks)),
                    ],
                )
            })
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
            database.execute(
                "CREATE TABLE IF NOT EXISTS private_marks (plugin TEXT NOT NULL, place INTEGER NOT NULL, name TEXT NOT NULL, marks INTEGER NOT NULL, PRIMARY KEY (plugin, place, name))",
            );
            let marks = saved_marks(&database);
            Mutex::new(Shelf { database, used: HashMap::new(), marks })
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

    /// What a saved value was made from.
    pub fn marks(&self, plugin: &str, place: Place, name: &str) -> Marks {
        self.with(Marks::NONE, |shelf| {
            shelf
                .marks
                .get(plugin)
                .and_then(|marks| marks.get(&(place as i64, name.to_owned())))
                .copied()
                .unwrap_or(Marks::NONE)
        })
    }

    /// What all values a plugin keeps in one place were made from.
    pub fn all_marks(&self, plugin: &str, place: Place) -> Marks {
        self.with(Marks::NONE, |shelf| {
            shelf
                .marks
                .get(plugin)
                .into_iter()
                .flatten()
                .filter(|((held_in, _), _)| *held_in == place as i64)
                .fold(Marks::NONE, |all, (_, marks)| all | *marks)
        })
    }

    pub fn set_marks(&self, plugin: &str, place: Place, name: &str, marks: Marks) {
        if self.marks(plugin, place, name) == marks {
            return;
        }

        self.with((), |shelf| {
            let known = shelf.marks.entry(plugin.to_owned()).or_default();
            let entry = (place as i64, name.to_owned());
            let named = [
                Bound::Text(plugin.as_bytes()),
                Bound::Integer(place as i64),
                Bound::Text(name.as_bytes()),
                Bound::Integer(i64::from(marks.bits())),
            ];

            let (query, bound) = if marks.is_empty() {
                known.remove(&entry);
                ("DELETE FROM private_marks WHERE plugin = ? AND place = ? AND name = ?", &named[..3])
            } else {
                known.insert(entry, marks);
                ("INSERT OR REPLACE INTO private_marks (plugin, place, name, marks) VALUES (?, ?, ?, ?)", &named[..])
            };

            if let Ok(mut statement) = shelf.database.prepare_bound(query, bound) {
                statement.step();
            }
        });
    }

    /// Everything a plugin stores, or nothing when some of it can't be read.
    pub fn contents(&self, plugin: &str) -> Option<Contents> {
        self.with(None, |shelf| {
            Some(Contents {
                values: shelf.values(plugin)?,
                marks: shelf.copied_marks(plugin),
            })
        })
    }

    /// Replaces everything a plugin stores at once, or changes nothing.
    pub fn replace_contents(&self, plugin: &str, contents: &Contents) -> bool {
        CHANGES.fetch_add(1, Ordering::Relaxed);
        self.with(false, |shelf| {
            if !shelf.database.execute("BEGIN IMMEDIATE") {
                return false;
            }

            let replaced =
                shelf.write_contents(plugin, contents) && shelf.database.execute("COMMIT");

            if !replaced {
                shelf.database.execute("ROLLBACK");
            }

            shelf.used.remove(plugin);
            shelf.marks = saved_marks(&shelf.database);

            replaced
        })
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
                    "INSERT OR IGNORE INTO private_marks (plugin, place, name, marks) SELECT ?, place, name, marks FROM private_marks WHERE plugin = ?",
                    &[to.as_bytes(), from.as_bytes()],
                )
                .step();
            shelf.marks = saved_marks(&shelf.database);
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
            let setting = (Place::Setting as i64).to_string();
            shelf
                .database
                .prepare(
                    "DELETE FROM private_marks WHERE plugin = ? AND place <> CAST(? AS INTEGER)",
                    &[plugin.as_bytes(), setting.as_bytes()],
                )
                .step();
            shelf.marks = saved_marks(&shelf.database);

            removed
        })
    }
}

#[cfg(test)]
mod tests {
    use astral_pluto_vm::marks::Marks;

    use serde_json::json;

    use super::{Place, Storage};

    #[test]
    fn marks_outlive_a_restart_and_go_with_the_data() {
        let file = std::env::temp_dir().join(format!("astral-marks-{}.db", std::process::id()));
        let path = file.to_string_lossy().into_owned();
        let _ = std::fs::remove_file(&file);
        let storage = Storage::open(&path, 1024);
        storage.set_marks("a", Place::Storage, "one", Marks::MESSAGE);
        storage.set_marks("a", Place::Setting, "one", Marks::ACCOUNT);
        storage.set_marks("a", Place::Table, "said", Marks::MESSAGE);
        storage.set_marks("a", Place::Table, "said", Marks::NONE);
        drop(storage);

        let storage = Storage::open(&path, 1024);
        assert_eq!(storage.marks("a", Place::Storage, "one"), Marks::MESSAGE);
        assert_eq!(storage.marks("a", Place::Table, "said"), Marks::NONE);
        assert_eq!(storage.marks("b", Place::Storage, "one"), Marks::NONE);
        assert_eq!(storage.all_marks("a", Place::Storage), Marks::MESSAGE);

        storage.copy("a", "b");
        assert_eq!(storage.marks("b", Place::Storage, "one"), Marks::MESSAGE);

        storage.remove_all("a");
        assert_eq!(storage.marks("a", Place::Storage, "one"), Marks::NONE);
        assert_eq!(
            storage.marks("a", Place::Setting, "one"),
            Marks::ACCOUNT,
            "settings are not part of the removed data"
        );
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn contents_come_back_with_their_marks() {
        let file = std::env::temp_dir().join(format!("astral-contents-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let storage = Storage::open(&file.to_string_lossy(), 1 << 20);
        let long = json!("long ".repeat(2000));
        storage.set("a", "long", &long);
        storage.set("a", "one", &json!([1]));
        storage.set("b", "one", &json!("other"));
        storage.set_marks("a", Place::Storage, "one", Marks::MESSAGE);
        storage.set_marks("a", Place::Table, "said", Marks::ACCOUNT);
        let (kept, used) = (storage.contents("a").expect("contents"), storage.used("a"));

        storage.set("a", "one", &json!({ "changed": true }));
        storage.remove("a", "long");
        storage.set("a", "two", &json!(2));
        storage.set_marks("a", Place::Storage, "one", Marks::NONE);
        assert!(storage.replace_contents("a", &kept));

        assert_eq!(storage.contents("a"), Some(kept));
        assert_eq!(storage.get("a", "long"), Some(long));
        assert_eq!(storage.used("a"), used);
        assert_eq!(storage.marks("a", Place::Storage, "one"), Marks::MESSAGE);
        assert_eq!(storage.marks("a", Place::Table, "said"), Marks::ACCOUNT);
        assert_eq!(storage.get("b", "one"), Some(json!("other")));
        let _ = std::fs::remove_file(&file);
    }
}
