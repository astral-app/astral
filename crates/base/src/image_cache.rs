use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::bridge::epoch_ms;
use crate::crypto::{hex, sha256};
use crate::disk_full;
use crate::files::{file_size, read_text, write_atomically};

const SHA256_HEX_LENGTH: usize = 64;

pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_CACHE_BYTES: u64 = 128 * 1024 * 1024;
const KEPT_AFTER_TRIM_BYTES: u64 = 112 * 1024 * 1024;
const MAX_PINS_PER_OWNER: usize = 512;
const KEPT_PIN_BYTES_PER_OWNER: u64 = 48 * 1024 * 1024;
const PINS_FILE: &str = "pins.toml";
const PREFETCH_LANES: usize = 4;
const LANES_PER_HOST: usize = 2;

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
static PINS: Mutex<Option<BTreeMap<String, BTreeSet<String>>>> = Mutex::new(None);
static STORED: Mutex<Option<Stored>> = Mutex::new(None);
static IN_FLIGHT: Mutex<Option<HashSet<String>>> = Mutex::new(None);

pub fn configure(directory: &Path) {
    let _ = std::fs::create_dir_all(directory);
    let _ = DIRECTORY.set(directory.to_path_buf());
}

pub fn directory() -> Option<&'static PathBuf> {
    DIRECTORY.get()
}

pub fn key(url: &str) -> String {
    hex(&sha256(url.as_bytes()))
}

pub fn is_image(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

pub fn read(url: &str) -> Option<Vec<u8>> {
    let path = directory()?.join(key(url));
    let bytes = read_text(&path)?;
    let _ = std::fs::File::options()
        .append(true)
        .open(&path)
        .and_then(|file| file.set_modified(std::time::SystemTime::now()));
    Some(bytes)
}

pub fn contains(url: &str) -> bool {
    directory().is_some_and(|directory| directory.join(key(url)).is_file())
}

fn pins() -> MutexGuard<'static, Option<BTreeMap<String, BTreeSet<String>>>> {
    let mut guard = PINS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.is_none() {
        let loaded = directory()
            .and_then(|directory| read_text(&directory.join(PINS_FILE)))
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        *guard = Some(loaded);
    }

    guard
}

fn save_pins(pinned: &BTreeMap<String, BTreeSet<String>>) {
    let Some(directory) = directory() else { return };

    if let Ok(text) = toml::to_string(pinned) {
        let _ = write_atomically(&directory.join(PINS_FILE), text.as_bytes());
    }
}

/// What the folder holds, and how much must be in it before looking for something to delete pays off.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stored {
    bytes: u64,
    trim_above: u64,
}

impl Stored {
    fn after_trim(bytes: u64) -> Stored {
        Stored {
            bytes,
            trim_above: MAX_CACHE_BYTES.max(bytes + MAX_CACHE_BYTES - KEPT_AFTER_TRIM_BYTES),
        }
    }
}

type Files = Vec<(std::time::SystemTime, u64, PathBuf)>;

fn key_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The pinned pictures to keep: for each owner the ones used last, up to its share.
fn kept_pins(files: &Files, pinned: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<String> {
    let mut used: BTreeMap<&str, u64> = BTreeMap::new();
    let mut kept = BTreeSet::new();

    for (_, size, path) in files.iter().rev() {
        let key = key_of(path);

        for owner in pinned.get(&key).into_iter().flatten() {
            let bytes = used.entry(owner).or_default();

            if *bytes + size <= KEPT_PIN_BYTES_PER_OWNER {
                *bytes += size;
                kept.insert(key.clone());
            }
        }
    }

    kept
}

pub fn pin(owner: &str, url: &str) -> bool {
    let mut guard = pins();
    let pinned = guard.get_or_insert_with(BTreeMap::new);
    let owned = pinned
        .values()
        .filter(|owners| owners.contains(owner))
        .count();
    let key = key(url);

    if owned >= MAX_PINS_PER_OWNER
        && !pinned
            .get(&key)
            .is_some_and(|owners| owners.contains(owner))
    {
        return false;
    }

    if pinned.entry(key).or_default().insert(owner.to_owned()) {
        save_pins(pinned);
    }

    true
}

pub fn unpin(owner: &str, url: &str) -> bool {
    let mut guard = pins();
    let pinned = guard.get_or_insert_with(BTreeMap::new);
    let key = key(url);

    let Some(owners) = pinned.get_mut(&key) else {
        return false;
    };

    if !owners.remove(owner) {
        return false;
    }

    let released = owners.is_empty();

    if released {
        pinned.remove(&key);
    }

    save_pins(pinned);
    released
}

pub fn forget_owner(owner: &str) {
    let mut guard = pins();
    let pinned = guard.get_or_insert_with(BTreeMap::new);
    let before = pinned.len();
    let mut changed = false;
    pinned.retain(|_, owners| {
        changed |= owners.remove(owner);
        !owners.is_empty()
    });

    if changed || pinned.len() != before {
        save_pins(pinned);
    }
}

/// Deletes the downloaded pictures that no addon asked to keep. Gives how much that freed.
pub fn clear() -> u64 {
    let Some(directory) = directory() else {
        return 0;
    };

    let kept: BTreeSet<String> = pins()
        .iter()
        .flat_map(|pinned| pinned.keys().cloned())
        .collect();
    let freed = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().len() == SHA256_HEX_LENGTH)
        .filter(|entry| !kept.contains(&key_of(&entry.path())))
        .filter_map(|entry| {
            let bytes = entry.metadata().ok()?.len();
            std::fs::remove_file(entry.path()).ok().map(|()| bytes)
        })
        .sum();

    *STORED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;

    freed
}

fn trim(directory: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return 0;
    };

    let mut files: Files = entries
        .flatten()
        .filter(|entry| entry.file_name().len() == SHA256_HEX_LENGTH)
        .filter_map(|entry| {
            let metadata = entry.metadata().ok()?;
            Some((metadata.modified().ok()?, metadata.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();

    if total <= MAX_CACHE_BYTES {
        return total;
    }

    files.sort();
    let pinned = pins()
        .as_ref()
        .map(|pinned| kept_pins(&files, pinned))
        .unwrap_or_default();

    for (_, size, path) in files {
        if total <= KEPT_AFTER_TRIM_BYTES {
            break;
        }

        if pinned.contains(&key_of(&path)) {
            continue;
        }

        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }

    total
}

fn stored_after(
    known: Option<Stored>,
    replaced: u64,
    added: u64,
    count_and_trim: impl FnOnce() -> u64,
) -> Stored {
    known
        .map(|stored| Stored {
            bytes: stored.bytes.saturating_sub(replaced).saturating_add(added),
            ..stored
        })
        .filter(|stored| stored.bytes <= stored.trim_above)
        .unwrap_or_else(|| Stored::after_trim(count_and_trim()))
}

pub fn store(url: &str, bytes: &[u8]) -> bool {
    let Some(directory) = directory() else {
        return false;
    };

    if !is_image(bytes) || bytes.len() as u64 > MAX_IMAGE_BYTES {
        return false;
    }

    if !disk_full::has_room(directory, epoch_ms()) {
        return false;
    }

    let path = directory.join(key(url));
    let mut stored = STORED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let replaced = file_size(&path);

    if !write_atomically(&path, bytes) {
        return false;
    }

    *stored = Some(stored_after(*stored, replaced, bytes.len() as u64, || {
        trim(directory)
    }));
    true
}

fn claim(url: &str) -> bool {
    let mut guard = IN_FLIGHT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .get_or_insert_with(HashSet::new)
        .insert(url.to_owned())
}

fn release(url: &str) {
    let mut guard = IN_FLIGHT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if let Some(urls) = guard.as_mut() {
        urls.remove(url);
    }
}

pub fn prefetch(urls: Vec<String>, fetch: fn(&str, u64) -> Option<Vec<u8>>) {
    let wanted: Vec<String> = urls
        .into_iter()
        .filter(|url| !contains(url) && claim(url))
        .collect();

    if wanted.is_empty() {
        return;
    }

    let lanes = wanted.len().min(PREFETCH_LANES);
    let queue = Arc::new(Mutex::new(Queue {
        waiting: wanted,
        busy: Vec::new(),
    }));

    for _ in 0..lanes {
        let queue = Arc::clone(&queue);
        crate::executor::spawn(move || {
            while let Some(url) = next(&queue) {
                if let Some(bytes) = fetch(&url, MAX_IMAGE_BYTES) {
                    store(&url, &bytes);
                }

                release(&url);
                locked(&queue).finished(&url);
            }
        });
    }
}

/// Pictures to download, of which one slow server may hold up only some lanes.
struct Queue {
    waiting: Vec<String>,
    busy: Vec<String>,
}

fn locked(queue: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    queue
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn next(queue: &Mutex<Queue>) -> Option<String> {
    locked(queue).take()
}

fn host(url: &str) -> &str {
    url.split('/').nth(2).unwrap_or_default()
}

impl Queue {
    fn take(&mut self) -> Option<String> {
        let free = self.waiting.iter().position(|url| {
            let lanes = self.busy.iter().filter(|busy| *busy == host(url)).count();
            lanes < LANES_PER_HOST
        })?;
        let url = self.waiting.remove(free);
        self.busy.push(host(&url).to_owned());

        Some(url)
    }

    fn finished(&mut self, url: &str) {
        if let Some(lane) = self.busy.iter().position(|busy| busy == host(url)) {
            self.busy.swap_remove(lane);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE_BYTES: u64 = 16 * 1024 * 1024;

    #[test]
    fn a_batch_counts_the_folder_once() {
        let mut counts = 0;
        let mut known = None;

        for _ in 0..64 {
            known = Some(stored_after(known, 0, 1024, || {
                counts += 1;
                1024
            }));
        }

        assert_eq!(
            (counts, known.map(|stored| stored.bytes)),
            (1, Some(64 * 1024))
        );
    }

    #[test]
    fn a_replaced_picture_counts_once_and_a_full_cache_is_counted_again() {
        let known = |bytes| Some(Stored::after_trim(bytes));
        assert_eq!(stored_after(known(5000), 1000, 1200, || 0).bytes, 5200);
        let full = Some(Stored {
            bytes: MAX_CACHE_BYTES,
            trim_above: MAX_CACHE_BYTES,
        });
        assert_eq!(stored_after(full, 0, 1, || 7).bytes, 7);
    }

    #[test]
    fn a_folder_full_of_pins_is_not_counted_for_every_picture() {
        let mut counts = 0;
        let mut known = None;

        for _ in 0..64 {
            known = Some(stored_after(known, 0, 1024, || {
                counts += 1;
                MAX_CACHE_BYTES * 2
            }));
        }

        assert_eq!(counts, 1);
    }

    #[test]
    fn an_owner_keeps_the_pins_it_used_last() {
        let file = |age: u64, name: &str| {
            let used = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(age);
            (used, PICTURE_BYTES, PathBuf::from(name))
        };

        let files = vec![file(1, "a"), file(2, "b"), file(3, "c"), file(4, "d")];
        let pinned = ["a", "b", "c", "d"]
            .into_iter()
            .map(|key| (key.to_owned(), BTreeSet::from(["addon".to_owned()])))
            .collect();

        assert_eq!(
            kept_pins(&files, &pinned),
            BTreeSet::from(["b".to_owned(), "c".to_owned(), "d".to_owned()])
        );
    }

    #[test]
    fn a_slow_server_leaves_lanes_for_others() {
        let mut queue = Queue {
            waiting: [
                "https://slow/1",
                "https://slow/2",
                "https://slow/3",
                "https://fast/1",
            ]
            .map(str::to_owned)
            .to_vec(),
            busy: Vec::new(),
        };

        let taken: Vec<String> = std::iter::from_fn(|| queue.take()).collect();
        assert_eq!(
            taken,
            ["https://slow/1", "https://slow/2", "https://fast/1"]
        );
        queue.finished("https://slow/1");
        assert_eq!(queue.take().as_deref(), Some("https://slow/3"));
    }

    #[test]
    fn trimming_leaves_room_and_drops_the_oldest_first() {
        let directory =
            std::env::temp_dir().join(format!("astral-image-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let start = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000);

        for age in 0..9u64 {
            let file = std::fs::File::create(directory.join(key(&age.to_string()))).unwrap();
            file.set_len(PICTURE_BYTES).unwrap();
            file.set_modified(start + std::time::Duration::from_secs(age))
                .unwrap();
        }

        assert_eq!(trim(&directory), KEPT_AFTER_TRIM_BYTES);
        assert_eq!(trim(&directory), KEPT_AFTER_TRIM_BYTES);
        let kept: Vec<bool> = (0..9u64)
            .map(|age| directory.join(key(&age.to_string())).exists())
            .collect();
        let _ = std::fs::remove_dir_all(&directory);
        assert_eq!(
            kept,
            [false, false, true, true, true, true, true, true, true]
        );
    }
}
