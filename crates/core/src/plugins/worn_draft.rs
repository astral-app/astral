//! The theme and packs a paired studio has the phone wear while they are edited. They take the place of the chosen
//! ones in memory alone, so the choice is never overwritten and is back as soon as the draft ends or Discord restarts.

use std::collections::BTreeSet;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use astral_addon_rules::bundle;
use serde_json::{Map, Value, json};

use super::packs;
use crate::support::disk;
use crate::support::toml_json;

pub const ID: &str = "astral.worn-draft";
pub const THEME: &str = "theme";
const FOLDER: &str = "worn-draft";
const THEME_FILE: &str = "theme.toml";
const KEPT_WITHOUT_NEWS: Duration = Duration::from_secs(30);
const LARGEST_FILE: u64 = 32 << 20;

struct Worn {
    kinds: BTreeSet<&'static str>,
    heard: SystemTime,
    changes: u64,
}

static WORN: Mutex<Option<Worn>> = Mutex::new(None);
static CHANGED: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

fn worn() -> MutexGuard<'static, Option<Worn>> {
    WORN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn changed() -> MutexGuard<'static, BTreeSet<&'static str>> {
    CHANGED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn folder(state: &Path) -> PathBuf {
    state.join(FOLDER)
}

/// Deletes the draft's files, those left by a Discord that closed while it wore one too.
pub fn clear(state: &Path) {
    let _ = disk::remove_dir_all(&folder(state));
}

fn checked(file: &str) -> Result<&'static str, String> {
    if file.contains("..") || file.contains('\\') {
        return Err(format!("{file} is not a file of a draft"));
    }

    bundle::part_of(file)
        .map(|part| part.kind)
        .ok_or_else(|| format!("{file} is not a file of a theme, a shader or a pack"))
}

/// Writes one part of a draft's file, which ends where the part ends.
pub fn write(state: &Path, file: &str, start: u64, bytes: &[u8]) -> Result<(), String> {
    let kind = checked(file)?;

    if start.saturating_add(bytes.len() as u64) > LARGEST_FILE {
        return Err(format!("{file} is larger than {} MB", LARGEST_FILE >> 20));
    }

    let path = folder(state).join(file);
    let failed = |error: std::io::Error| format!("could not write {file}: {error}");

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }

    let mut open = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(start == 0)
        .open(&path)
        .map_err(failed)?;

    if open.metadata().map_err(failed)?.len() != start {
        return Err(format!("a part of {file} is missing"));
    }

    open.seek(SeekFrom::Start(start)).map_err(failed)?;
    open.write_all(bytes).map_err(failed)?;
    changed().insert(kind);

    Ok(())
}

/// Removes a file of the draft, so what Discord has shows there.
pub fn remove(state: &Path, file: &str) -> Result<(), String> {
    changed().insert(checked(file)?);
    let _ = std::fs::remove_file(folder(state).join(file));

    Ok(())
}

/// Wears the draft's files as the theme and packs of these kinds. Answers which kinds have to be drawn again.
pub fn wear(state: &Path, wanted: &[&str]) -> Result<Vec<&'static str>, String> {
    let mut kinds = BTreeSet::new();

    for kind in wanted {
        let part = bundle::PARTS
            .iter()
            .find(|part| part.kind == *kind)
            .ok_or_else(|| format!("{kind} can't be worn as a draft"))?;

        let manifest = if part.kind == THEME {
            THEME_FILE.to_owned()
        } else {
            format!("{}{}", part.path, bundle::MANIFEST)
        };

        if !folder(state).join(&manifest).is_file() {
            return Err(format!("the draft has no {manifest}"));
        }

        kinds.insert(part.kind);
    }

    let mut worn = worn();
    let changes = worn.as_ref().map_or(0, |worn| worn.changes) + 1;
    let before = worn.take().map(|worn| worn.kinds).unwrap_or_default();
    let mut shown: BTreeSet<&'static str> = before.symmetric_difference(&kinds).copied().collect();
    shown.extend(std::mem::take(&mut *changed()).intersection(&kinds));
    *worn = Some(Worn {
        kinds,
        heard: SystemTime::now(),
        changes,
    });

    Ok(shown.into_iter().collect())
}

/// Notes that the studio is still there. False when no draft is worn any more.
pub fn hear() -> bool {
    worn()
        .as_mut()
        .map(|worn| worn.heard = SystemTime::now())
        .is_some()
}

pub fn is_worn() -> bool {
    worn().is_some()
}

/// Whether the studio has been silent for so long that it must be gone.
pub fn is_abandoned() -> bool {
    worn().as_ref().is_some_and(|worn| {
        worn.heard
            .elapsed()
            .is_ok_and(|silence| silence > KEPT_WITHOUT_NEWS)
    })
}

/// Takes the draft off and deletes it. Answers which kinds have to be drawn again.
pub fn stop(state: &Path) -> Vec<&'static str> {
    let kinds = worn().take().map(|worn| worn.kinds).unwrap_or_default();
    clear(state);
    changed().clear();

    kinds.into_iter().collect()
}

/// Ends the draft of one kind, because its owner chose another addon on the phone.
pub fn give_way(kind: &str) {
    if let Some(worn) = worn().as_mut() {
        worn.kinds.retain(|worn| *worn != kind);
    }
}

pub fn wears(kind: &str) -> bool {
    worn()
        .as_ref()
        .is_some_and(|worn| worn.kinds.contains(kind))
}

/// A number that changes each time the draft does, for what is remembered by a pack's age.
pub fn changes() -> u64 {
    worn().as_ref().map_or(0, |worn| worn.changes)
}

fn table(file: &Path) -> Option<Value> {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| toml_json::parse(&text))
        .filter(Value::is_object)
}

pub fn theme(state: &Path) -> Option<Value> {
    wears(THEME)
        .then(|| table(&folder(state).join(THEME_FILE)))
        .flatten()
}

/// The worn pack of a kind such as "icon-pack", with its folder, as an installed one is listed.
pub fn pack(state: &Path, kind: &str) -> Option<Value> {
    if !wears(kind) {
        return None;
    }

    let directory = folder(state).join(kind);
    let mut manifest = table(&directory.join(bundle::MANIFEST))?;
    manifest["id"] = json!(ID);
    manifest["directory"] = json!(directory.to_string_lossy());

    Some(manifest)
}

/// The emoji of a worn pack, which come from its folder and not from the marketplace.
pub fn emoji(pack: &Value) -> Option<packs::EmojiFiles> {
    let directory = PathBuf::from(pack["directory"].as_str()?);
    let files: Map<String, Value> = [packs::EMOJI_FOLDER, packs::ANIMATED_FOLDER]
        .into_iter()
        .flat_map(|folder| {
            std::fs::read_dir(directory.join(folder))
                .into_iter()
                .flatten()
                .flatten()
                .map(move |entry| format!("{folder}{}", entry.file_name().to_string_lossy()))
        })
        .map(|name| (name, Value::Null))
        .collect();

    Some(packs::emoji_files(
        format!("file://{}/", directory.to_string_lossy()),
        &json!({ "files": files }),
    ))
}
