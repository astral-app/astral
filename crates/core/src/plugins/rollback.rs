use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{data_rollback, store};
use crate::support::crypto::{hex, sha256};
use crate::support::disk;
use crate::support::files::{is_staging_name, read_text, write_atomically};
use crate::support::toml_json;

const PREVIOUS_SUFFIX: &str = ".previous";
const UNDONE_SUFFIX: &str = ".undone";
const RESTORING_SUFFIX: &str = ".restoring";
const INSTALLING_SUFFIX: &str = ".installing";
const UNFLUSHED_SUFFIX: &str = ".unflushed";
const UNDOING_SUFFIX: &str = ".undoing";
const REPLACED_SUFFIX: &str = ".replaced";
const MANIFEST: &str = "manifest.toml";

pub fn previous_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{PREVIOUS_SUFFIX}"))
}

fn undone_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{UNDONE_SUFFIX}"))
}

fn undoing_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{UNDOING_SUFFIX}"))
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
    let _ = disk::remove_file(&undone_path(root, identifier));
}

fn kept_identifier<'a>(name: &'a str, suffix: &str) -> Option<&'a str> {
    name.strip_prefix('.')?
        .strip_suffix(suffix)
        .filter(|identifier| !identifier.is_empty())
}

fn kept(root: &Path, suffix: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };

    let mut identifiers: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            kept_identifier(&entry.file_name().to_string_lossy(), suffix).map(str::to_owned)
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
    let _ = disk::remove_dir_all(&replaced);

    let is_replaced = crate::lua::host::while_files_change(identifier, || {
        if target.exists() && disk::rename(&target, &replaced).is_err() {
            return false;
        }

        if disk::rename(staging, &target).is_err() {
            let _ = disk::rename(&replaced, &target);
            return false;
        }

        true
    });

    if is_replaced {
        let _ = disk::remove_dir_all(&replaced);
    }

    is_replaced
}

fn is_leftover(name: &str) -> bool {
    [INSTALLING_SUFFIX, RESTORING_SUFFIX]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

fn unflushed_path(root: &Path, identifier: &str) -> PathBuf {
    root.join(format!(".{identifier}{UNFLUSHED_SUFFIX}"))
}

/// Notes that an addon's files may not be on the disk yet, so a start after a power cut checks them.
pub fn expect_flush(root: &Path, identifier: &str) -> bool {
    write_atomically(&unflushed_path(root, identifier), b"")
}

pub fn flush_installed(root: &Path, identifier: &str) {
    let mut found = Vec::new();
    store::files_of(&root.join(identifier), "", &mut found);

    if found
        .iter()
        .all(|(_, path)| disk::flush_written(path).is_ok())
    {
        let _ = disk::remove_file(&unflushed_path(root, identifier));
    }
}

fn matches_signature(folder: &Path) -> bool {
    let Some(signature) = std::fs::read_to_string(folder.join("signature"))
        .ok()
        .and_then(|text| toml_json::parse(&text))
    else {
        return false;
    };

    signature["files"].as_object().is_some_and(|files| {
        files.iter().all(|(relative, digest)| {
            std::fs::read(folder.join(relative))
                .is_ok_and(|contents| digest.as_str() == Some(&hex(&sha256(&contents))))
        })
    })
}

/// Brings back every addon whose replacement was cut off between moving the old version away and the new one in,
/// and deletes what else a cut-off install left.
pub fn finish_replacements(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name();

        let Some(name) = name.to_str().and_then(|name| name.strip_prefix('.')) else {
            continue;
        };

        if let Some(identifier) = name.strip_suffix(UNFLUSHED_SUFFIX) {
            let target = root.join(identifier);

            if target.exists() && !matches_signature(&target) {
                let _ = disk::remove_dir_all(&target);
            }

            let _ = disk::remove_file(&entry.path());
        } else if let Some(identifier) = name.strip_suffix(REPLACED_SUFFIX) {
            let target = root.join(identifier);

            if target.exists() {
                let _ = disk::remove_dir_all(&entry.path());
            } else {
                let _ = disk::rename(&entry.path(), &target);
            }
        } else if is_leftover(name) {
            let _ = disk::remove_dir_all(&entry.path());
        } else if is_staging_name(name) {
            let _ = disk::remove_file(&entry.path());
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
            let _ = disk::remove_dir_all(staging);
            return Err("could not remember the installed version".to_owned());
        }

        data_rollback::updating(root, identifier);
    }

    if !swap_in(root, identifier, staging) {
        let _ = disk::remove_dir_all(staging);

        if let Some(previous) = previous {
            restore(root, identifier, &previous);
        }

        return Err("could not install the package".to_owned());
    }

    let remembered = read_version(&marker).unwrap_or_default();
    store::prune(&store, identifier, &[&version, &remembered]);
    Ok(())
}

fn undo(root: &Path, identifier: &str) -> bool {
    let marker = undoing_path(root, identifier);
    let version = read_version(&marker).unwrap_or_default();
    let installed = installed_version(&root.join(identifier));
    let earlier = undone_version(root, identifier);
    let undone = installed.filter(|installed| *installed != version);

    if let Some(undone) = &undone {
        remember_undone(root, identifier, undone);
    }

    let restored = restore(root, identifier, &version);

    if restored {
        data_rollback::return_soon(root, identifier);
    } else if let Some(earlier) = earlier {
        remember_undone(root, identifier, &earlier);
    } else {
        forget_undone(root, identifier);
    }

    let _ = disk::remove_file(&marker);

    restored
}

/// Takes back the updates whose removal was cut off, and names those addons.
pub fn finish_roll_backs(root: &Path) -> Vec<String> {
    kept(root, UNDOING_SUFFIX)
        .into_iter()
        .filter(|identifier| undo(root, identifier))
        .collect()
}

pub fn roll_back(root: &Path) -> Vec<String> {
    for identifier in kept(root, PREVIOUS_SUFFIX) {
        let _ = disk::rename(
            &previous_path(root, &identifier),
            &undoing_path(root, &identifier),
        );
    }

    finish_roll_backs(root)
}

pub fn settle(root: &Path) {
    for identifier in kept(root, PREVIOUS_SUFFIX) {
        let _ = disk::remove_file(&previous_path(root, &identifier));
        forget_undone(root, &identifier);
        data_rollback::forget(root, &identifier);
    }

    store::sweep(&store::root_beside(root));
}

pub fn settle_one(root: &Path, identifier: &str) {
    let _ = disk::remove_file(&previous_path(root, identifier));
    data_rollback::forget(root, identifier);
}

pub fn forget(root: &Path, identifier: &str) {
    let store = store::root_beside(root);
    let _ = disk::remove_file(&previous_path(root, identifier));
    forget_undone(root, identifier);
    data_rollback::forget(root, identifier);
    store::forget(&store, identifier);
}
