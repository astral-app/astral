use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::bridge::epoch_ms;
use crate::crypto::{hex, sha256};
use crate::disk_full;
use crate::files::{file_size, read_text, write_atomically};

const SHA256_HEX_LENGTH: usize = 64;

pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_CACHE_BYTES: u64 = 128 * 1024 * 1024;
const KEPT_AFTER_TRIM_BYTES: u64 = 112 * 1024 * 1024;
const MAX_PINS_PER_OWNER: usize = 512;
const PINS_FILE: &str = "pins.toml";

static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
static PINS: Mutex<Option<BTreeMap<String, BTreeSet<String>>>> = Mutex::new(None);
static STORED_BYTES: Mutex<Option<u64>> = Mutex::new(None);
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

fn pinned_keys() -> BTreeSet<String> {
    pins()
        .as_ref()
        .map(|pinned| pinned.keys().cloned().collect())
        .unwrap_or_default()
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

fn trim(directory: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return 0;
    };

    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = entries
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

    let pinned = pinned_keys();
    files.sort();

    for (_, size, path) in files {
        if total <= KEPT_AFTER_TRIM_BYTES {
            break;
        }

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();

        if pinned.contains(&name) {
            continue;
        }

        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }

    total
}

fn total_after(
    known: Option<u64>,
    replaced: u64,
    added: u64,
    count_and_trim: impl FnOnce() -> u64,
) -> u64 {
    known
        .map(|total| total.saturating_sub(replaced).saturating_add(added))
        .filter(|total| *total <= MAX_CACHE_BYTES)
        .unwrap_or_else(count_and_trim)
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
    let mut stored = STORED_BYTES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let replaced = file_size(&path);

    if !write_atomically(&path, bytes) {
        return false;
    }

    *stored = Some(total_after(*stored, replaced, bytes.len() as u64, || {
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

    crate::executor::spawn(move || {
        for url in wanted {
            if let Some(bytes) = fetch(&url, MAX_IMAGE_BYTES) {
                store(&url, &bytes);
            }

            release(&url);
        }
    });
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
            known = Some(total_after(known, 0, 1024, || {
                counts += 1;
                1024
            }));
        }

        assert_eq!((counts, known), (1, Some(64 * 1024)));
    }

    #[test]
    fn a_replaced_picture_counts_once_and_a_full_cache_is_counted_again() {
        assert_eq!(total_after(Some(5000), 1000, 1200, || 0), 5200);
        assert_eq!(total_after(Some(MAX_CACHE_BYTES), 0, 1, || 7), 7);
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
