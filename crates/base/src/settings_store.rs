use core::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Map, Value, json};

use crate::bridge::{bytes, path};
use crate::files::{list_directory, read_text, remove, write_atomically};
use crate::log::{ERROR, INFO, WARNING, log};
use crate::toml_json::members_without_nulls;
pub use crate::toml_json::without_nulls;

const CATEGORY: &str = "settings";

static CHANGE_LISTENER: OnceLock<fn(&[Value])> = OnceLock::new();

pub fn on_change(listener: fn(&[Value])) {
    let _ = CHANGE_LISTENER.set(listener);
}

const SAVE_DELAY: Duration = Duration::from_millis(500);
const FIRST_RETRY: Duration = Duration::from_secs(2);
const LONGEST_RETRY: Duration = Duration::from_secs(300);
const CORRUPT_BACKUPS_KEPT: usize = 3;

#[derive(Clone, Copy, PartialEq, Default)]
struct Stamp {
    exists: bool,
    modified: Option<SystemTime>,
    size: u64,
}

/// What astral itself last wrote. Whoever holds it is the only one writing the file.
#[derive(Default)]
struct Written {
    generation: u64,
    stamp: Stamp,
}

struct Change {
    generation: u64,
    entry: Value,
}

/// The settings as they were at one moment, to be written while others go on using the store.
struct Snapshot {
    path: PathBuf,
    contents: String,
    generation: u64,
    written: Arc<Mutex<Written>>,
}

impl Snapshot {
    fn write(&self) -> bool {
        let mut written = locked(&self.written);

        if written.generation >= self.generation {
            return true;
        }

        if !write_atomically(&self.path, self.contents.as_bytes()) {
            return false;
        }

        *written = Written {
            generation: self.generation,
            stamp: stamp_of(&self.path),
        };

        true
    }
}

pub struct Store {
    path: PathBuf,
    data: Map<String, Value>,
    stamp: Stamp,
    dirty: bool,
    journal: Vec<Change>,
    generation: u64,
    settled: u64,
    written: Arc<Mutex<Written>>,
    replaced: bool,
    unreadable: bool,
    recheck: Duration,
    checked_at: Option<Instant>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stamp_of(path: &Path) -> Stamp {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Stamp {
            exists: true,
            modified: metadata.modified().ok(),
            size: metadata.len(),
        },
        _ => Stamp::default(),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut joined = path.as_os_str().to_owned();
    joined.push(suffix);

    PathBuf::from(joined)
}

fn key_path(key: &str) -> Vec<&str> {
    key.split('.').collect()
}

fn remove_path(object: &mut Map<String, Value>, parts: &[&str]) -> bool {
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };

    if rest.is_empty() {
        return object.remove(*first).is_some();
    }

    let Some(Value::Object(child)) = object.get_mut(*first) else {
        return false;
    };

    if !remove_path(child, rest) {
        return false;
    }

    if child.is_empty() {
        object.remove(*first);
    }

    true
}

impl Store {
    pub fn new(path: PathBuf, recheck: Duration) -> Self {
        Store {
            path,
            data: Map::new(),
            stamp: Stamp::default(),
            dirty: false,
            journal: Vec::new(),
            generation: 0,
            settled: 0,
            written: Arc::default(),
            replaced: false,
            unreadable: false,
            recheck,
            checked_at: None,
        }
    }

    fn stamp_on_disk(&self) -> Stamp {
        stamp_of(&self.path)
    }

    fn changed(&mut self, entry: Value) {
        self.dirty = true;
        self.generation += 1;
        self.journal.push(Change {
            generation: self.generation,
            entry,
        });
    }

    fn adopt(&mut self, contents: &[u8]) -> bool {
        let Some(members) = std::str::from_utf8(contents)
            .ok()
            .and_then(|text| toml::from_str::<Map<String, Value>>(text).ok())
        else {
            return false;
        };

        self.data = members;

        true
    }

    fn refresh_locked(&mut self, before_write: bool) {
        if self.dirty {
            return;
        }

        let now = Instant::now();

        if !before_write
            && self
                .checked_at
                .is_some_and(|checked| now.duration_since(checked) < self.recheck)
        {
            return;
        }

        self.checked_at = Some(now);
        let current = self.stamp_on_disk();

        if current == self.stamp || !current.exists {
            return;
        }

        if let Some(contents) = read_text(&self.path) {
            self.adopt(&contents);
        }

        self.stamp = current;
    }

    fn find(&mut self, store: &str, key: &str) -> Option<&Value> {
        self.refresh_locked(false);
        let mut current = self.data.get(store).filter(|value| value.is_object())?;

        if key.is_empty() {
            return Some(current);
        }

        for part in key_path(key) {
            current = current.as_object()?.get(part)?;
        }

        (!current.is_null()).then_some(current)
    }

    fn set_locked(&mut self, store: &str, key: &str, value: Value) {
        self.changed(json!({"store": store, "key": key, "value": value}));
        let payload = self
            .data
            .entry(store.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));

        if !payload.is_object() {
            *payload = Value::Object(Map::new());
        }

        let parts = key_path(key);
        let mut current = payload;

        for part in &parts[..parts.len() - 1] {
            let Some(object) = current.as_object_mut() else {
                return;
            };

            let next = object
                .entry(part.to_string())
                .or_insert_with(|| Value::Object(Map::new()));

            if !next.is_object() {
                *next = Value::Object(Map::new());
            }

            current = next;
        }

        if let Some(object) = current.as_object_mut() {
            object.insert(parts[parts.len() - 1].to_owned(), value);
        }
    }

    fn remove_locked(&mut self, store: &str, key: &str) {
        let Some(Value::Object(payload)) = self.data.get_mut(store) else {
            return;
        };

        if !remove_path(payload, &key_path(key)) {
            return;
        }

        let empty = payload.is_empty();
        self.changed(json!({"store": store, "key": key, "remove": true}));

        if empty {
            self.data.remove(store);
        }
    }

    fn apply_locked(&mut self, changes: &[Value]) {
        for change in changes {
            let Some(store) = change.get("store").and_then(Value::as_str) else {
                continue;
            };

            if change.get("clear").and_then(Value::as_bool) == Some(true) {
                let erased = self.data.remove(store).is_some();

                if erased {
                    self.changed(json!({"store": store, "clear": true}));
                }

                continue;
            }

            let Some(key) = change.get("key").and_then(Value::as_str) else {
                continue;
            };

            if change.get("remove").and_then(Value::as_bool) == Some(true) {
                self.remove_locked(store, key);
            } else {
                self.set_locked(
                    store,
                    key,
                    change.get("value").cloned().unwrap_or(Value::Null),
                );
            }
        }
    }

    fn dump(&self) -> String {
        let stores = members_without_nulls(&self.data);

        toml::to_string(&stores).unwrap_or_else(|error| {
            log(
                ERROR,
                CATEGORY,
                &format!("Failed to encode settings as TOML: {error}"),
            );
            String::new()
        })
    }

    fn reset(&mut self) {
        self.data = Map::new();

        if !self.unreadable {
            write_atomically(&self.path, b"");
        }
    }

    fn corrupt_prefix(&self) -> String {
        format!(
            "{}.corrupt-",
            self.path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    }

    fn prune_corrupt_backups(&self) {
        let Some(directory) = self.path.parent() else {
            return;
        };

        let prefix = self.corrupt_prefix();
        let mut backups: Vec<(i64, Vec<u8>)> = list_directory(directory)
            .into_iter()
            .filter_map(|name| {
                let text = std::str::from_utf8(&name).ok()?;
                let stamp = text.strip_prefix(&prefix)?.parse::<i64>().ok()?;
                Some((stamp, name))
            })
            .collect();
        backups.sort();
        let excess = backups.len().saturating_sub(CORRUPT_BACKUPS_KEPT);

        for (_, name) in &backups[..excess] {
            remove(&directory.join(std::ffi::OsStr::new(
                std::str::from_utf8(name).unwrap_or_default(),
            )));
        }
    }

    fn backup_corrupt(&self) {
        let seconds = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let backup = with_suffix(&self.path, &format!(".corrupt-{seconds}"));

        if std::fs::copy(&self.path, &backup).is_err() {
            log(ERROR, CATEGORY, "Failed to back up corrupt settings.toml.");
            return;
        }

        log(
            ERROR,
            CATEGORY,
            &format!("Backed up corrupt settings.toml to {}", backup.display()),
        );
        self.prune_corrupt_backups();
    }

    fn last_good(&self) -> PathBuf {
        with_suffix(&self.path, ".good")
    }

    fn keep_last_good(&self, contents: &[u8]) {
        if contents.trim_ascii().is_empty()
            || read_text(&self.last_good()).as_deref() == Some(contents)
        {
            return;
        }

        if !write_atomically(&self.last_good(), contents) {
            log(
                WARNING,
                CATEGORY,
                "Failed to save the last good settings.toml.",
            );
        }
    }

    fn restore_last_good(&mut self) -> bool {
        remove(&with_suffix(&self.path, ".bin"));

        let Some(good) = read_text(&self.last_good()) else {
            return false;
        };

        if !self.adopt(&good) || !write_atomically(&self.path, &good) {
            return false;
        }

        log(
            ERROR,
            CATEGORY,
            "settings.toml was corrupt; restored the last good copy.",
        );
        log(WARNING, "astral", "restored");

        true
    }

    pub fn load(&mut self) {
        let contents = read_text(&self.path);
        self.unreadable = contents.is_none() && self.path.exists();

        if self.unreadable {
            log(
                WARNING,
                CATEGORY,
                "settings.toml exists but cannot be read, as before the first unlock; leaving it untouched.",
            );
        }

        let Some(contents) = contents else {
            self.reset();
            return;
        };

        if self.adopt(&contents) {
            self.keep_last_good(&contents);
        } else {
            self.backup_corrupt();

            if !self.restore_last_good() {
                log(
                    ERROR,
                    CATEGORY,
                    "settings.toml is corrupt and has no last good copy; resetting it.",
                );
                log(WARNING, "astral", "reset");
                self.reset();
                return;
            }
        }

        self.stamp = self.stamp_on_disk();
        self.dirty = false;
        self.replaced = false;
        self.journal.clear();
    }

    fn merge_external(&mut self) {
        if self.replaced || !self.stamp.exists {
            return;
        }

        let current = self.stamp_on_disk();

        if !current.exists || current == self.stamp {
            return;
        }

        let Some(contents) = read_text(&self.path) else {
            return;
        };

        if !self.adopt(&contents) {
            return;
        }

        let journal: Vec<Value> = std::mem::take(&mut self.journal)
            .into_iter()
            .map(|change| change.entry)
            .collect();
        self.apply_locked(&journal);
        self.stamp = current;
        log(
            INFO,
            CATEGORY,
            "settings.toml changed on disk while changes were pending; merged them.",
        );
    }

    /// Takes the stamp of what was written while the store was in use, so it is not taken for someone else's edit.
    fn know_own_write(&mut self, written: &Written) {
        if written.generation > self.settled {
            self.stamp = written.stamp;
        }
    }

    fn settle(&mut self, generation: u64, stamp: Stamp) {
        self.stamp = stamp;
        self.settled = generation;

        if self.generation == generation {
            self.dirty = false;
            self.replaced = false;
        }

        let kept = self
            .journal
            .partition_point(|change| change.generation <= generation);
        let saved: Vec<Value> = self
            .journal
            .drain(..kept)
            .map(|change| change.entry)
            .collect();

        if let Some(listener) = CHANGE_LISTENER.get()
            && !saved.is_empty()
        {
            listener(&saved);
        }
    }

    pub fn save(&mut self) -> bool {
        if self.unreadable {
            return false;
        }

        let written = Arc::clone(&self.written);
        let mut written = locked(&written);
        self.know_own_write(&written);

        if !self.dirty && self.stamp.exists && self.stamp_on_disk() == self.stamp {
            return true;
        }

        self.merge_external();

        if !write_atomically(&self.path, self.dump().as_bytes()) {
            return false;
        }

        *written = Written {
            generation: self.generation,
            stamp: self.stamp_on_disk(),
        };

        self.settle(self.generation, written.stamp);

        true
    }

    fn snapshot_to_write(&mut self) -> Option<Snapshot> {
        if self.unreadable || !self.dirty {
            return None;
        }

        let written = Arc::clone(&self.written);
        self.know_own_write(&locked(&written));
        self.merge_external();

        Some(Snapshot {
            path: self.path.clone(),
            contents: self.dump(),
            generation: self.generation,
            written,
        })
    }

    fn finish(&mut self, snapshot: &Snapshot) {
        let written = locked(&snapshot.written);

        if self.settled < snapshot.generation {
            self.settle(snapshot.generation, written.stamp);
        }
    }

    pub fn reload(&mut self) {
        if !self.dirty && self.stamp.exists && self.stamp_on_disk() == self.stamp {
            return;
        }

        self.load();
    }

    pub fn refresh(&mut self) {
        if self.dirty && !self.unreadable {
            self.merge_external();
            return;
        }

        if self.stamp.exists && self.stamp_on_disk() == self.stamp {
            return;
        }

        self.load();
    }

    pub fn snapshot(&mut self) -> Value {
        self.refresh_locked(false);

        Value::Object(self.data.clone())
    }

    pub fn replace(&mut self, json: &[u8]) -> bool {
        let Ok(Value::Object(parsed)) = serde_json::from_slice::<Value>(json) else {
            return false;
        };

        self.data = parsed;
        self.dirty = true;
        self.generation += 1;
        self.replaced = true;
        self.journal.clear();

        true
    }

    pub fn get(&mut self, store: &str, key: &str) -> Option<Value> {
        self.find(store, key).cloned()
    }

    pub fn get_boolean(&mut self, store: &str, key: &str, fallback: bool) -> bool {
        match self.find(store, key) {
            Some(Value::Bool(flag)) => *flag,
            Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
            Some(Value::String(text)) => matches!(text.as_str(), "true" | "1" | "yes"),
            _ => fallback,
        }
    }

    pub fn get_string(&mut self, store: &str, key: &str) -> Option<String> {
        self.find(store, key)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    pub fn set(&mut self, store: &str, key: &str, value: Value) -> bool {
        self.refresh_locked(true);

        if self.find(store, key) == Some(&value) {
            return false;
        }

        self.set_locked(store, key, value);

        true
    }

    pub fn remove(&mut self, store: &str, key: &str) {
        self.refresh_locked(true);
        self.remove_locked(store, key);
    }

    pub fn stage(&mut self, changes: &[u8]) -> bool {
        let Ok(Value::Array(changes)) = serde_json::from_slice::<Value>(changes) else {
            return false;
        };

        self.refresh_locked(true);
        self.apply_locked(&changes);

        true
    }
}

pub struct AstralSettingsHandle(Mutex<Store>);

fn lock(handle: *const AstralSettingsHandle) -> Option<MutexGuard<'static, Store>> {
    let handle = unsafe { handle.as_ref() }?;

    Some(locked(&handle.0))
}

struct Waiting {
    stores: Vec<usize>,
    scheduled: bool,
    away: bool,
    failures: u32,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    stores: Vec::new(),
    scheduled: false,
    away: true,
    failures: 0,
});

static WRITING: Mutex<()> = Mutex::new(());

fn wait_for_flush(store: usize) {
    let mut waiting = locked(&WAITING);

    if !waiting.stores.contains(&store) {
        waiting.stores.push(store);
    }
}

/// Saves a store shortly, together with what else changes until then. While Discord is not on screen it may be
/// ended at any time, so the store is saved at once.
pub unsafe fn save_soon(handle: *const AstralSettingsHandle) {
    if handle.is_null() {
        return;
    }

    wait_for_flush(handle as usize);
    let mut waiting = locked(&WAITING);

    if waiting.away {
        drop(waiting);
        flush();
        return;
    }

    if !std::mem::replace(&mut waiting.scheduled, true) {
        drop(waiting);
        crate::executor::after(SAVE_DELAY, flush);
    }
}

fn flush_store(store: usize) -> bool {
    let handle = store as *const AstralSettingsHandle;

    let Some(snapshot) = lock(handle).and_then(|mut store| store.snapshot_to_write()) else {
        return true;
    };

    if !snapshot.write() {
        return false;
    }

    if let Some(mut store) = lock(handle) {
        store.finish(&snapshot);
    }

    true
}

/// Writes every store with changes that wait to be saved, and returns once they are on the disk. A store that
/// could not be written is tried again, less often each time.
pub fn flush() {
    let _writing = locked(&WRITING);

    let stores = {
        let mut waiting = locked(&WAITING);
        waiting.scheduled = false;
        std::mem::take(&mut waiting.stores)
    };

    let mut failed = false;

    for store in stores {
        if !flush_store(store) {
            failed = true;
            wait_for_flush(store);
        }
    }

    if failed {
        try_again_later();
    } else {
        locked(&WAITING).failures = 0;
    }
}

fn retry_delay(failures: u32) -> Duration {
    FIRST_RETRY
        .saturating_mul(1 << failures.min(16))
        .min(LONGEST_RETRY)
}

fn try_again_later() {
    let mut waiting = locked(&WAITING);

    if std::mem::replace(&mut waiting.scheduled, true) {
        return;
    }

    let delay = retry_delay(waiting.failures);
    waiting.failures = waiting.failures.saturating_add(1);
    drop(waiting);
    log(
        WARNING,
        CATEGORY,
        &format!("Failed to save settings.toml; trying again in {delay:?}."),
    );
    crate::executor::after(delay, flush);
}

/// Notes whether Discord is on screen, and saves what waits when it is not.
pub fn set_away(away: bool) {
    locked(&WAITING).away = away;

    if away {
        flush();
    }
}

pub unsafe fn store(handle: *const AstralSettingsHandle) -> Option<MutexGuard<'static, Store>> {
    lock(handle)
}

fn text<'a>(data: *const c_char, length: usize) -> &'a str {
    std::str::from_utf8(bytes(data, length)).unwrap_or("")
}

pub unsafe fn astral_settings_open(
    file: *const c_char,
    length: usize,
    recheck_ms: u64,
) -> *mut AstralSettingsHandle {
    let store = Store::new(
        path(file, length).to_path_buf(),
        Duration::from_millis(recheck_ms),
    );

    Box::into_raw(Box::new(AstralSettingsHandle(Mutex::new(store))))
}

pub unsafe fn astral_settings_set(
    handle: *const AstralSettingsHandle,
    store: *const c_char,
    store_length: usize,
    key: *const c_char,
    key_length: usize,
    json: *const c_char,
    json_length: usize,
) -> c_int {
    let Ok(value) = serde_json::from_slice::<Value>(bytes(json, json_length)) else {
        return 0;
    };

    lock(handle).map_or(0, |mut settings| {
        c_int::from(settings.set(text(store, store_length), text(key, key_length), value))
    })
}
