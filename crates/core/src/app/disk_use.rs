//! What astral's folder on the phone holds, and which addon each file belongs to.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::Metadata;
use std::path::{Component, Path, PathBuf};

const PICTURES: &str = "image-cache";
const PLUGINS: &str = "plugins";
const THEMES: &str = "themes";
const STORE: &str = "store";
const FILES: &str = "plugin-files";
const DATABASES: &str = "plugin-databases";
const DATABASE: &str = ".sqlite";
const DEEPEST: usize = 16;

/// What the files that are only ever downloaded again or kept for going back belong to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    Addon(String),
    Pictures,
    OlderVersions,
    Astral,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Use {
    pub total: u64,
    pub owners: BTreeMap<Owner, u64>,
}

impl Use {
    /// Moves what an addon saved in the shared database from astral's share to the addon's.
    pub fn credit(&mut self, addon: &str, bytes: u64) {
        let shared = self.owners.entry(Owner::Astral).or_default();
        let moved = bytes.min(*shared);
        *shared -= moved;

        if moved > 0 {
            *self
                .owners
                .entry(Owner::Addon(addon.to_owned()))
                .or_default() += moved;
        }
    }

    /// Everything that takes up space, the biggest first.
    pub fn biggest_first(&self) -> Vec<(Owner, u64)> {
        let mut owners: Vec<_> = self
            .owners
            .iter()
            .filter(|(_, bytes)| **bytes > 0)
            .map(|(owner, bytes)| (owner.clone(), *bytes))
            .collect();
        owners.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));

        owners
    }
}

fn owner_of(relative: &Path) -> Owner {
    let mut parts = relative.components().filter_map(|part| match part {
        Component::Normal(name) => name.to_str(),
        _ => None,
    });
    let folder = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    let addon = |name: &str| Owner::Addon(name.to_owned());

    match folder {
        PICTURES => Owner::Pictures,
        STORE => Owner::OlderVersions,
        PLUGINS if name.starts_with('.') => Owner::OlderVersions,
        PLUGINS | FILES if !name.is_empty() => addon(name),
        THEMES => name.strip_suffix(".toml").map_or(Owner::Astral, addon),
        DATABASES => name
            .split_once(DATABASE)
            .map_or(Owner::Astral, |(name, _)| addon(name)),
        _ => Owner::Astral,
    }
}

#[cfg(unix)]
fn identity(metadata: &Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;

    Some((metadata.dev(), metadata.ino()))
}

/// The studio's phone keeps its files in memory, where no two share a place.
#[cfg(not(unix))]
fn identity(_metadata: &Metadata) -> Option<(u64, u64)> {
    None
}

fn walk(folder: &Path, depth: usize, found: &mut Vec<(PathBuf, Metadata)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };

        if metadata.is_dir() && depth < DEEPEST {
            walk(&entry.path(), depth + 1, found);
        } else if metadata.is_file() {
            found.push((entry.path(), metadata));
        }
    }
}

/// Adds up a folder. A file that two places share through a hard link counts once, for the addon that uses it.
pub fn measure(root: &Path) -> Use {
    let mut files = Vec::new();
    walk(root, 0, &mut files);

    let mut owned: Vec<(Owner, Metadata)> = files
        .into_iter()
        .filter_map(|(path, metadata)| Some((owner_of(path.strip_prefix(root).ok()?), metadata)))
        .collect();
    owned.sort_by(|left, right| left.0.cmp(&right.0));

    let mut counted = BTreeSet::new();
    let mut used = Use::default();

    for (owner, metadata) in owned {
        if identity(&metadata).is_none_or(|file| counted.insert(file)) {
            used.total += metadata.len();
            *used.owners.entry(owner).or_default() += metadata.len();
        }
    }

    used
}
