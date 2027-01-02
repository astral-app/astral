use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::support::crypto::{hex, sha256};
use crate::support::disk;
use crate::support::files::{is_staging_name, write_atomically, write_unflushed};
use crate::support::toml_json;

const STORE_FOLDER: &str = "store";
const OBJECTS: &str = "objects";
const VERSIONS: &str = "versions";
const MANIFEST_EXTENSION: &str = "toml";
const DIGEST_LENGTH: usize = 64;
const FAN_OUT: usize = 2;
const LINKING_SUFFIX: &str = ".linking";
pub const KEPT_VERSIONS: usize = 2;
const FRESH_OBJECT: std::time::Duration = std::time::Duration::from_secs(600);

pub fn root_beside(installed_root: &Path) -> PathBuf {
    installed_root
        .parent()
        .unwrap_or(installed_root)
        .join(STORE_FOLDER)
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == DIGEST_LENGTH && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'))
}

pub fn object_path(store: &Path, digest: &str) -> PathBuf {
    store
        .join(OBJECTS)
        .join(&digest[..FAN_OUT.min(digest.len())])
        .join(digest)
}

pub fn has(store: &Path, digest: &str) -> bool {
    if !valid_digest(digest) {
        return false;
    }

    let path = object_path(store, digest);
    let intact = std::fs::read(&path).is_ok_and(|contents| hex(&sha256(&contents)) == digest);

    if !intact {
        let _ = disk::remove_file(&path);
    }

    intact
}

pub fn put(store: &Path, contents: &[u8]) -> Option<String> {
    put_with(store, contents, write_atomically)
}

pub fn put_unflushed(store: &Path, contents: &[u8]) -> Option<String> {
    put_with(store, contents, write_unflushed)
}

fn put_with(store: &Path, contents: &[u8], write: fn(&Path, &[u8]) -> bool) -> Option<String> {
    let digest = hex(&sha256(contents));
    let path = object_path(store, &digest);

    if path.exists() || write(&path, contents) {
        Some(digest)
    } else {
        None
    }
}

pub fn link_into(store: &Path, digest: &str, destination: &Path) -> bool {
    let source = object_path(store, digest);

    let Some(parent) = destination.parent() else {
        return false;
    };

    if disk::create_dir_all(parent).is_err() {
        return false;
    }

    let mut linking = destination.as_os_str().to_owned();
    linking.push(LINKING_SUFFIX);
    let linking = PathBuf::from(linking);
    let _ = disk::remove_file(&linking);
    let made = disk::hard_link(&source, &linking).is_ok() || disk::copy(&source, &linking).is_ok();

    if made && disk::rename(&linking, destination).is_ok() {
        let _ = disk::remove_file(&linking);
        return true;
    }

    let _ = disk::remove_file(&linking);
    false
}

fn versions_folder(store: &Path, identifier: &str) -> PathBuf {
    store.join(VERSIONS).join(identifier)
}

fn manifest_path(store: &Path, identifier: &str, version: &str) -> PathBuf {
    versions_folder(store, identifier).join(format!("{version}.{MANIFEST_EXTENSION}"))
}

pub(super) fn files_of(folder: &Path, prefix: &str, into: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();

        let relative = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };

        let path = entry.path();

        if path.is_dir() {
            files_of(&path, &relative, into);
        } else {
            into.push((relative, path));
        }
    }
}

fn manifest_text(files: &BTreeMap<String, String>) -> String {
    let mut text = String::from("[files]\n");

    for (relative, digest) in files {
        text.push_str(&format!(
            "{} = \"{digest}\"\n",
            Value::String(relative.clone())
        ));
    }

    text
}

pub fn record(store: &Path, identifier: &str, version: &str, folder: &Path) -> Result<(), String> {
    if !valid_name(identifier) || !valid_name(version) {
        return Err(format!("can't store {identifier} {version}: bad name"));
    }

    let mut found = Vec::new();
    files_of(folder, "", &mut found);
    let mut files = BTreeMap::new();

    for (relative, path) in found {
        let contents = std::fs::read(&path)
            .map_err(|error| format!("can't store {identifier} {relative}: {error}"))?;
        let digest =
            put(store, &contents).ok_or_else(|| format!("can't store {identifier} {relative}"))?;
        link_into(store, &digest, &path);
        files.insert(relative, digest);
    }

    if write_atomically(
        &manifest_path(store, identifier, version),
        manifest_text(&files).as_bytes(),
    ) {
        Ok(())
    } else {
        Err(format!("can't record {identifier} {version}"))
    }
}

pub fn manifest(store: &Path, identifier: &str, version: &str) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(manifest_path(store, identifier, version)).ok()?;
    let files = toml_json::parse(&text)?.get("files")?.as_object()?.clone();

    files
        .into_iter()
        .map(|(relative, digest)| Some((relative, digest.as_str()?.to_owned())))
        .collect()
}

fn safe_relative(relative: &str) -> bool {
    !relative.is_empty()
        && !relative.starts_with('/')
        && relative
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

pub fn materialize(
    store: &Path,
    identifier: &str,
    version: &str,
    destination: &Path,
) -> Result<(), String> {
    let files = manifest(store, identifier, version)
        .ok_or_else(|| format!("{identifier} {version} isn't in the store"))?;
    let _ = disk::remove_dir_all(destination);

    for (relative, digest) in &files {
        if !safe_relative(relative)
            || !has(store, digest)
            || !link_into(store, digest, &destination.join(relative))
        {
            let _ = disk::remove_dir_all(destination);
            return Err(format!("{identifier} {version} is missing {relative}"));
        }
    }

    Ok(())
}

fn modified(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(std::time::UNIX_EPOCH)
}

pub fn versions(store: &Path, identifier: &str) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(versions_folder(store, identifier)) else {
        return Vec::new();
    };

    let mut found: Vec<(std::time::SystemTime, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let version = path
                .file_name()?
                .to_str()?
                .strip_suffix(&format!(".{MANIFEST_EXTENSION}"))?
                .to_owned();

            Some((modified(&path), version))
        })
        .collect();
    found.sort();
    found.reverse();

    found.into_iter().map(|(_, version)| version).collect()
}

pub fn prune(store: &Path, identifier: &str, keep: &[&str]) {
    let kept: BTreeSet<&str> = keep.iter().copied().collect();

    for version in versions(store, identifier).iter().skip(KEPT_VERSIONS) {
        if !kept.contains(version.as_str()) {
            let _ = disk::remove_file(&manifest_path(store, identifier, version));
        }
    }
}

pub fn forget(store: &Path, identifier: &str) {
    let _ = disk::remove_dir_all(&versions_folder(store, identifier));
}

fn referenced(store: &Path) -> BTreeSet<String> {
    let mut manifests = Vec::new();
    files_of(&store.join(VERSIONS), "", &mut manifests);

    manifests
        .into_iter()
        .filter_map(|(_, path)| std::fs::read_to_string(path).ok())
        .filter_map(|text| toml_json::parse(&text))
        .filter_map(|manifest| manifest.get("files")?.as_object().cloned())
        .flat_map(|files| {
            files
                .into_iter()
                .filter_map(|(_, digest)| digest.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn fresh(path: &Path) -> bool {
    modified(path).elapsed().is_ok_and(|age| age < FRESH_OBJECT)
}

fn drop_half_written_manifests(store: &Path) {
    let mut manifests = Vec::new();
    files_of(&store.join(VERSIONS), "", &mut manifests);

    for (relative, path) in manifests {
        if is_staging_name(&relative) && !fresh(&path) {
            let _ = disk::remove_file(&path);
        }
    }
}

pub fn sweep(store: &Path) -> usize {
    drop_half_written_manifests(store);
    let keep = referenced(store);
    let mut objects = Vec::new();
    files_of(&store.join(OBJECTS), "", &mut objects);

    objects
        .into_iter()
        .filter(|(_, path)| {
            let digest = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            !keep.contains(digest) && !fresh(path)
        })
        .filter(|(_, path)| disk::remove_file(path).is_ok())
        .count()
}
