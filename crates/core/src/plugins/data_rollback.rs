use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::on_disk::{self, Places};
use super::storage::{Contents, Storage, decode, encode};
use crate::settings::store::Store;
use crate::support::disk;
use crate::support::files::{read_text, write_atomically};
use crate::support::log::{ERROR, WARNING, log};

const KEPT_SUFFIX: &str = ".data";
const RETURNING_SUFFIX: &str = ".returning";
const NEWER_SUFFIX: &str = ".newer";
const FILES_SUFFIX: &str = ".files";
const BUCKET: &str = "plugins";
const LARGEST_COPY: usize = 512 << 10;

/// What an addon saved in settings and in the key-value store. Its files and its database lie in a folder beside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Data {
    settings: Value,
    saved: Contents,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    finished: bool,
    data: Data,
}

fn path(root: &Path, identifier: &str, suffix: &str) -> PathBuf {
    root.join(format!(".{identifier}{suffix}"))
}

fn settings_key(identifier: &str) -> String {
    format!("{identifier}.setting")
}

pub fn read(store: &mut Store, storage: &Storage, identifier: &str) -> Option<Data> {
    Some(Data {
        settings: store
            .get(BUCKET, &settings_key(identifier))
            .unwrap_or_default(),
        saved: storage.contents(identifier)?,
    })
}

fn put(store: &mut Store, storage: &Storage, identifier: &str, data: &Data) -> bool {
    if !storage.replace_contents(identifier, &data.saved) {
        return false;
    }

    let key = settings_key(identifier);

    if data.settings.is_null() {
        store.remove(BUCKET, &key);
    } else {
        store.set(BUCKET, &key, data.settings.clone());
    }

    store.save()
}

fn read_copy(path: &Path) -> Option<Kept> {
    serde_json::from_value(decode(&read_text(path)?)?).ok()
}

fn encoded(copy: &Kept) -> Option<Vec<u8>> {
    serde_json::to_string(copy).ok().map(|text| encode(&text))
}

fn folder(copy: &Path) -> PathBuf {
    PathBuf::from(format!("{}{FILES_SUFFIX}", copy.display()))
}

fn places(root: &Path) -> Places {
    Places::within(root.parent().unwrap_or(root))
}

fn remove(path: &Path) {
    let _ = disk::remove_file(path);
    on_disk::remove(&folder(path));
}

fn rename(from: &Path, to: &Path) {
    remove(to);
    let _ = disk::rename(from, to);
    let _ = disk::rename(&folder(from), &folder(to));
}

fn identifiers(root: &Path, suffix: &str) -> Vec<String> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let identifier = name.to_str()?.strip_prefix('.')?.strip_suffix(suffix)?;
            Some(identifier.to_owned())
        })
        .collect()
}

/// Keeps what an addon saved up to an update. One that saved too much is rolled back without its data.
pub fn keep(root: &Path, identifier: &str, data: Data, finished: bool) {
    let kept = path(root, identifier, KEPT_SUFFIX);
    let copy = Kept { finished, data };
    let written = encoded(&copy)
        .filter(|contents| contents.len() <= LARGEST_COPY)
        .is_some_and(|contents| write_atomically(&kept, &contents));

    if !written {
        remove(&kept);
        log(
            WARNING,
            "store",
            &format!("Failed to keep the data of {identifier} from before its update"),
        );
    } else if !places(root).copy_to(identifier, &folder(&kept)) {
        log(
            WARNING,
            "store",
            &format!("The files and database of {identifier} are too large to keep for a rollback"),
        );
    }
}

fn is_unfinished(root: &Path, identifier: &str) -> bool {
    read_copy(&path(root, identifier, KEPT_SUFFIX)).is_some_and(|copy| !copy.finished)
}

/// Marks the kept data of an addon that got its previous version back, so it is put back before addons start.
pub fn return_soon(root: &Path, identifier: &str) {
    let kept = path(root, identifier, KEPT_SUFFIX);

    if kept.exists() {
        remove(&path(root, identifier, NEWER_SUFFIX));
        rename(&kept, &path(root, identifier, RETURNING_SUFFIX));
    }
}

fn set_aside(root: &Path, identifier: &str, data: Data) -> bool {
    let newer = path(root, identifier, NEWER_SUFFIX);

    if newer.exists() {
        return true;
    }

    let copy = Kept {
        finished: true,
        data,
    };

    let has_older_files = folder(&path(root, identifier, RETURNING_SUFFIX)).exists();

    (!has_older_files || places(root).copy_to(identifier, &folder(&newer)))
        && encoded(&copy).is_some_and(|contents| write_atomically(&newer, &contents))
}

/// Puts the older data back. When that fails its only copy stays, so the next start tries again.
fn put_back(root: &Path, identifier: &str, store: &mut Store, storage: &Storage) -> bool {
    let returning = path(root, identifier, RETURNING_SUFFIX);
    let copy = read_copy(&returning);
    let is_readable = copy.is_some();
    let returned = copy.is_some_and(|copy| {
        read(store, storage, identifier).is_some_and(|newer| set_aside(root, identifier, newer))
            && put(store, storage, identifier, &copy.data)
            && places(root).put_back(identifier, &folder(&returning))
    });

    if returned || !is_readable {
        remove(&returning);
    }

    if !returned {
        log(
            ERROR,
            "store",
            &format!("Failed to put back the data of {identifier}"),
        );
    }

    returned
}

/// Puts back the data of addons that were rolled back and names them. Runs before any addon starts.
pub fn before_start(root: &Path, store: &mut Store, storage: &Storage) -> Vec<String> {
    for identifier in identifiers(root, KEPT_SUFFIX) {
        if is_unfinished(root, &identifier)
            && let Some(data) = read(store, storage, &identifier)
        {
            keep(root, &identifier, data, true);
        }
    }

    identifiers(root, RETURNING_SUFFIX)
        .into_iter()
        .filter(|identifier| put_back(root, identifier, store, storage))
        .collect()
}

/// The addons that run on their older data, while the newer data is set aside.
pub fn on_older_data(root: &Path) -> Vec<String> {
    identifiers(root, NEWER_SUFFIX)
}

pub fn has_newer(root: &Path, identifier: &str) -> bool {
    path(root, identifier, NEWER_SUFFIX).exists()
}

pub fn use_newer(root: &Path, identifier: &str, store: &mut Store, storage: &Storage) -> bool {
    let newer = path(root, identifier, NEWER_SUFFIX);
    let used = read_copy(&newer).is_some_and(|copy| {
        put(store, storage, identifier, &copy.data)
            && places(root).put_back(identifier, &folder(&newer))
    });

    if used {
        remove(&newer);
    }

    used
}

pub fn forget(root: &Path, identifier: &str) {
    for suffix in [KEPT_SUFFIX, RETURNING_SUFFIX, NEWER_SUFFIX] {
        remove(&path(root, identifier, suffix));
    }
}

fn with_live<T>(work: impl FnOnce(&mut Store, &Storage) -> T) -> Option<T> {
    let mut store = crate::app::state::app()?.settings()?;

    Some(work(&mut store, crate::lua::host::api::storage()))
}

fn read_live(identifier: &str) -> Option<Data> {
    with_live(|store, storage| read(store, storage, identifier)).flatten()
}

/// Keeps what the installed version saved, just before an update replaces it.
pub fn updating(root: &Path, identifier: &str) {
    remove(&path(root, identifier, RETURNING_SUFFIX));

    if let Some(data) = read_live(identifier) {
        keep(root, identifier, data, false);
    }
}

/// Adds what the replaced version saved while it stopped. Runs before the new version starts.
pub fn old_version_stopped(root: &Path, identifier: &str) {
    if is_unfinished(root, identifier)
        && let Some(data) = read_live(identifier)
    {
        keep(root, identifier, data, true);
    }
}

pub fn before_start_here(root: &Path) -> Vec<String> {
    let waiting = [KEPT_SUFFIX, RETURNING_SUFFIX]
        .iter()
        .any(|suffix| !identifiers(root, suffix).is_empty());

    if !waiting {
        return Vec::new();
    }

    with_live(|store, storage| before_start(root, store, storage)).unwrap_or_default()
}

pub fn use_newer_here(root: &Path, identifier: &str) -> bool {
    with_live(|store, storage| use_newer(root, identifier, store, storage)).unwrap_or(false)
}
