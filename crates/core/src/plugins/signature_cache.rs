use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::support::crypto::{hex, sha256};
use crate::support::files::write_atomically;

const CACHE_FILE: &str = "signatures.toml";
const MAX_ENTRIES: usize = 2048;
const MAX_REMEMBERED: usize = 512;

static FILE: OnceLock<PathBuf> = OnceLock::new();
static VERIFIED: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(None);

pub fn configure(state: &Path) {
    let _ = FILE.set(state.join(CACHE_FILE));
}

pub fn verified(key: &[u8], directory: &str, main: &str, verify: impl FnOnce() -> bool) -> bool {
    let entry = format!("{directory}\n{main}");

    let Some(fingerprint) = fingerprint(key, Path::new(directory)) else {
        return verify();
    };

    if remembered().as_ref().and_then(|known| known.get(&entry)) == Some(&fingerprint) {
        return true;
    }

    let passed = verify();

    if passed {
        remember(entry, fingerprint);
    }

    passed
}

pub fn forget_all() {
    *remembered() = Some(BTreeMap::new());
}

fn remembered() -> MutexGuard<'static, Option<BTreeMap<String, String>>> {
    let mut guard = VERIFIED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.is_none() {
        let loaded = FILE
            .get()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        *guard = Some(loaded);
    }

    guard
}

fn remember(entry: String, fingerprint: String) {
    let mut guard = remembered();
    let known = guard.get_or_insert_with(BTreeMap::new);

    if known.len() >= MAX_REMEMBERED && !known.contains_key(&entry) {
        known.clear();
    }

    known.insert(entry, fingerprint);
    let Some(file) = FILE.get() else { return };

    if let Ok(text) = toml::to_string(known) {
        let _ = write_atomically(file, text.as_bytes());
    }
}

fn fingerprint(key: &[u8], root: &Path) -> Option<String> {
    let mut lines = vec![hex(&sha256(key))];
    let mut pending = vec![root.to_path_buf()];
    let mut entries = 0;

    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).ok()? {
            let entry = entry.ok()?;
            entries += 1;
            let metadata = fs::symlink_metadata(entry.path()).ok()?;

            if entries > MAX_ENTRIES || metadata.file_type().is_symlink() {
                return None;
            }

            let full = entry.path();
            let relative = full.strip_prefix(root).ok()?.to_str()?.to_owned();

            if metadata.is_dir() {
                pending.push(full);
            } else if metadata.is_file() {
                lines.push(format!("{relative} {}", stamp(&metadata)));
            }
        }
    }

    lines.sort_unstable();
    Some(hex(&sha256(lines.join("\n").as_bytes())))
}

#[cfg(unix)]
fn stamp(metadata: &fs::Metadata) -> String {
    use std::os::unix::fs::MetadataExt;
    format!(
        "{} {} {}.{} {}.{}",
        metadata.len(),
        metadata.ino(),
        metadata.mtime(),
        metadata.mtime_nsec(),
        metadata.ctime(),
        metadata.ctime_nsec()
    )
}

#[cfg(not(unix))]
fn stamp(metadata: &fs::Metadata) -> String {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    format!("{} {modified}", metadata.len())
}
