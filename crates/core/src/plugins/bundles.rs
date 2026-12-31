use std::collections::HashSet;
use std::path::Path;

use astral_addon_rules::bundle;
use serde_json::{Map, Value, json};

use crate::support::bridge::path;
use crate::support::disk;
use crate::support::files::{join_path, list_directory, read_text, resolve_inside};
use crate::support::toml_json;

const DISCORD: &str = "discord";
const LABEL: &str = "bundle";
const PREVIOUS: &str = ".previous";
const INSTALLING: &str = ".installing";

pub struct Bundle {
    pub manifest: Value,
    pub directory: Vec<u8>,
    pub bundled: bool,
}

pub fn text(object: &Value, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn read(root: &[u8], name: &[u8], bundled: bool) -> Option<Bundle> {
    let directory = resolve_inside(root, name)?;
    let file = resolve_inside(&directory, bundle::MANIFEST.as_bytes())?;
    let contents = read_text(path(file.as_ptr().cast(), file.len()))?;
    let manifest = toml_json::parse(std::str::from_utf8(&contents).ok()?)?;
    let id = text(&manifest, "id");
    let valid = id.as_bytes() == name && id != DISCORD && !text(&manifest, "name").is_empty();

    valid.then(|| Bundle {
        manifest,
        directory,
        bundled,
    })
}

/// Every bundle on this device. A folder left by a cut-off install never has its manifest's id as its name.
pub fn installed(state: &[u8], resources: &[u8]) -> Vec<Bundle> {
    let mut seen = HashSet::new();

    [(state, false), (resources, true)]
        .into_iter()
        .flat_map(|(root, bundled)| {
            let root = join_path(root, bundle::FOLDER.as_bytes());

            list_directory(path(root.as_ptr().cast(), root.len()))
                .into_iter()
                .filter_map(move |name| read(&root, &name, bundled))
                .collect::<Vec<_>>()
        })
        .filter(|bundle| seen.insert(text(&bundle.manifest, "id")))
        .collect()
}

/// Labels a part with the bundle it is from, whose version is the one that says when it changed.
pub fn label(part: &mut Value, bundle: &Bundle) -> bool {
    if text(part, "id") != text(&bundle.manifest, "id") {
        return false;
    }

    part[LABEL] = json!(text(&bundle.manifest, "name"));
    part["version"] = json!(text(&bundle.manifest, "version"));

    if part.get("authors").is_none()
        && let Some(authors) = bundle.manifest.get("authors")
    {
        part["authors"] = authors.clone();
    }

    true
}

pub fn is_part(entry: &Value) -> bool {
    entry.get(LABEL).is_some()
}

/// Drops the claim to be part of a bundle from an addon installed on its own, which only `label` may make.
pub fn standalone(mut addon: Value) -> Value {
    if let Some(fields) = addon.as_object_mut() {
        fields.remove(LABEL);
    }

    addon
}

/// Puts back each bundle and pack an install had moved aside when Discord closed before the new one took its
/// place, and deletes what else a cut-off install left, so an uninstalled one never comes back from it.
pub fn recover(state: &Path) {
    for folder in super::packs::FOLDERS.into_iter().chain([bundle::FOLDER]) {
        recover_in(&state.join(folder));
    }
}

fn recover_in(root: &Path) {
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();

        let Some(leftover) = name.strip_prefix('.') else {
            continue;
        };

        let previous = leftover
            .strip_suffix(PREVIOUS)
            .map(|identifier| root.join(identifier));

        match previous {
            Some(home) if !home.exists() => {
                let _ = disk::rename(&entry.path(), &home);
            }
            None if !leftover.ends_with(INSTALLING) => {}
            _ => {
                let _ = disk::remove_dir_all(&entry.path());
            }
        }
    }
}

pub fn problem(identifier: &str, files: &[(String, String)], staging: &Path) -> Option<String> {
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();

    bundle::problems(identifier, &names, &|relative| {
        std::fs::read_to_string(staging.join(relative)).ok()
    })
    .into_iter()
    .next()
}

pub fn unexpected(files: &[(String, String)]) -> Option<&str> {
    files
        .iter()
        .map(|(name, _)| name.as_str())
        .find(|name| *name != bundle::MANIFEST && bundle::part_of(name).is_none())
}

pub fn holds_emoji(files: &[(String, String)]) -> bool {
    files
        .iter()
        .any(|(name, _)| name.starts_with(bundle::EMOJI_PART))
}

pub fn served_from_origin(relative: &str) -> bool {
    relative
        .strip_prefix(bundle::EMOJI_PART)
        .is_some_and(super::packs::served_from_origin)
}

/// The emoji images a bundle's signature lists, under the names an emoji pack's own would have.
pub fn signed_emoji(signed: &Value) -> Value {
    let files: Map<String, Value> = signed["files"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, digest)| {
            let name = name.strip_prefix(bundle::EMOJI_PART)?;

            Some((name.to_owned(), digest.clone()))
        })
        .collect();

    json!({ "files": files })
}
