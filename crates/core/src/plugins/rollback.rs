use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{data_rollback, store};
use crate::support::files::{read_text, write_atomically};
use crate::support::toml_json;

const PREVIOUS_SUFFIX: &str = ".previous";
const UNDONE_SUFFIX: &str = ".undone";
const RESTORING_SUFFIX: &str = ".restoring";
const REPLACED_SUFFIX: &str = ".replaced";
const MANIFEST: &str = "manifest.toml";

pub fn previous_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{PREVIOUS_SUFFIX}"))
}

fn undone_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{UNDONE_SUFFIX}"))
}

fn read_version(marker: &Path) -> Option<String> {
    let version = String::from_utf8(read_text(marker)?).ok()?;

    Some(version.trim().to_owned()).filter(|version| !version.is_empty())
}

/// The version of an addon that was taken back because Discord kept crashing at launch with it.
pub fn undone_version(root: &Path, identifier: &str) -> Option<String> {
    read_version(&undone_path(root, identifier))
}

fn remember_undone(root: &Path, identifier: &str, version: &str) {
    if !write_atomically(&undone_path(root, identifier), version.as_bytes()) {
        crate::support::log::log(
            crate::support::log::ERROR,
            "store",
            &format!("Failed to remember that {identifier} {version} was undone"),
        );
    }
}

fn forget_undone(root: &Path, identifier: &str) {
    let _ = std::fs::remove_file(undone_path(root, identifier));
}

fn kept_identifier(name: &str) -> Option<&str> {
    name.strip_prefix('.')?
        .strip_suffix(PREVIOUS_SUFFIX)
        .filter(|identifier| !identifier.is_empty())
}

fn kept(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut identifiers: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            kept_identifier(&entry.file_name().to_string_lossy()).map(str::to_owned)
        })
        .collect();
    identifiers.sort();

    identifiers
}

pub fn installed_version(folder: &Path) -> Option<String> {
    let text = String::from_utf8(read_text(&folder.join(MANIFEST))?).ok()?;

    toml_json::parse(&text)?
        .get("version")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn swap_in(root: &Path, identifier: &str, staging: &Path) -> bool {
    let target = root.join(identifier);
    let replaced = root.join(format!(".{identifier}{REPLACED_SUFFIX}"));
    let _ = std::fs::remove_dir_all(&replaced);

    if target.exists() && std::fs::rename(&target, &replaced).is_err() {
        return false;
    }

    if std::fs::rename(staging, &target).is_err() {
        let _ = std::fs::rename(&replaced, &target);
        return false;
    }

    let _ = std::fs::remove_dir_all(&replaced);
    true
}

/// Brings back every addon whose replacement was cut off between moving the old version away and the new one in.
pub fn finish_replacements(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();

        let Some(identifier) = name
            .to_str()
            .and_then(|name| name.strip_prefix('.')?.strip_suffix(REPLACED_SUFFIX))
        else {
            continue;
        };

        let target = root.join(identifier);

        if target.exists() {
            let _ = std::fs::remove_dir_all(entry.path());
        } else {
            let _ = std::fs::rename(entry.path(), &target);
        }
    }
}

fn restore(root: &Path, identifier: &str, version: &str) -> bool {
    let store = store::root_beside(root);
    let restoring = root.join(format!(".{identifier}{RESTORING_SUFFIX}"));

    store::materialize(&store, identifier, version, &restoring).is_ok()
        && swap_in(root, identifier, &restoring)
}

pub fn replace_keeping_previous(
    root: &Path,
    identifier: &str,
    staging: &Path,
) -> Result<(), String> {
    let store = store::root_beside(root);
    let target = root.join(identifier);
    let marker = previous_path(root, identifier);
    let previous = installed_version(&target);
    let version = installed_version(staging).unwrap_or_default();

    if let Err(failure) = store::record(&store, identifier, &version, staging) {
        crate::support::log::log(
            crate::support::log::ERROR,
            "store",
            &format!("Failed to store {identifier} {version}: {failure}"),
        );
    }

    if let Some(previous) = previous.as_deref().filter(|previous| *previous != version)
        && !marker.exists()
    {
        if !write_atomically(&marker, previous.as_bytes()) {
            let _ = std::fs::remove_dir_all(staging);
            return Err("could not remember the installed version".to_owned());
        }

        data_rollback::updating(root, identifier);
    }

    if !swap_in(root, identifier, staging) {
        let _ = std::fs::remove_dir_all(staging);

        if let Some(previous) = previous {
            restore(root, identifier, &previous);
        }

        return Err("could not install the package".to_owned());
    }

    let remembered = read_version(&marker).unwrap_or_default();
    store::prune(&store, identifier, &[&version, &remembered]);
    Ok(())
}

pub fn roll_back(root: &Path) -> Vec<String> {
    kept(root)
        .into_iter()
        .filter(|identifier| {
            let marker = previous_path(root, identifier);
            let version = read_version(&marker).unwrap_or_default();
            let undone = installed_version(&root.join(identifier));
            let restored = restore(root, identifier, &version);

            if restored {
                data_rollback::return_soon(root, identifier);
            }

            let _ = std::fs::remove_file(&marker);

            if let Some(undone) = undone.filter(|_| restored) {
                remember_undone(root, identifier, &undone);
            }

            restored
        })
        .collect()
}

pub fn settle(root: &Path) {
    for identifier in kept(root) {
        let _ = std::fs::remove_file(previous_path(root, &identifier));
        forget_undone(root, &identifier);
        data_rollback::forget(root, &identifier);
    }

    store::sweep(&store::root_beside(root));
}

pub fn settle_one(root: &Path, identifier: &str) {
    let _ = std::fs::remove_file(previous_path(root, identifier));
    data_rollback::forget(root, identifier);
}

pub fn forget(root: &Path, identifier: &str) {
    let store = store::root_beside(root);
    let _ = std::fs::remove_file(previous_path(root, identifier));
    forget_undone(root, identifier);
    data_rollback::forget(root, identifier);
    store::forget(&store, identifier);
}
