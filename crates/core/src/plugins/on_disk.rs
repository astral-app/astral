//! An addon's files and its database, copied and put back as a whole.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::lua::plugins::{database, files};
use crate::support::disk;

const LARGEST_COPY: u64 = 8 << 20;
const DATABASE: &str = ".database.sqlite";

/// Where every addon's files and databases are.
pub struct Places {
    pub files: PathBuf,
    pub databases: PathBuf,
}

/// What one addon keeps there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub files: BTreeMap<String, Vec<u8>>,
    pub database: Option<Vec<u8>>,
}

impl Places {
    /// The places in the folder that holds astral's own.
    pub fn within(state: &Path) -> Self {
        Self {
            files: state.join("plugin-files"),
            databases: state.join("plugin-databases"),
        }
    }

    pub fn of_this_phone() -> Option<Self> {
        crate::lua::host::api::saved_places().map(|(files, databases)| Self { files, databases })
    }

    fn database(&self, identifier: &str) -> PathBuf {
        database::path(&self.databases, identifier)
    }

    pub fn used(&self, identifier: &str) -> u64 {
        files::used(&self.files, identifier) + database::used(&self.database(identifier))
    }

    pub fn read(&self, identifier: &str) -> Kept {
        Kept {
            files: files::list(&self.files, identifier)
                .into_iter()
                .filter_map(|(name, _)| {
                    let contents = files::read(&self.files, identifier, &name)?;
                    Some((name, contents))
                })
                .collect(),
            database: database::copy(&self.database(identifier)),
        }
    }

    /// Puts files and a database in the place of those the addon has now.
    pub fn replace(&self, identifier: &str, kept: &Kept) -> bool {
        files::remove_all(&self.files, identifier);
        let are_written = kept.files.iter().all(|(name, contents)| {
            files::valid_name(name)
                && matches!(
                    files::write(&self.files, identifier, name, contents),
                    files::Written::Saved
                )
        });
        let file = self.database(identifier);

        let is_replaced = match &kept.database {
            Some(contents) => database::replace(&file, contents),
            None => {
                database::remove(&file);
                true
            }
        };

        are_written && is_replaced
    }

    /// Copies what the addon keeps into a folder, unless it is too much.
    pub fn copy_to(&self, identifier: &str, folder: &Path) -> bool {
        remove(folder);

        if self.used(identifier) > LARGEST_COPY || disk::create_dir_all(folder).is_err() {
            return false;
        }

        let kept = self.read(identifier);
        let are_written = kept
            .files
            .iter()
            .map(|(name, contents)| (name.as_str(), contents))
            .chain(kept.database.iter().map(|contents| (DATABASE, contents)))
            .all(|(name, contents)| std::fs::write(folder.join(name), contents).is_ok());

        if !are_written {
            remove(folder);
        }

        are_written
    }

    /// Puts back what `copy_to` copied. Without a copy everything stays as it is.
    pub fn put_back(&self, identifier: &str, folder: &Path) -> bool {
        let Ok(listing) = std::fs::read_dir(folder) else {
            return true;
        };
        let mut files: BTreeMap<String, Vec<u8>> = listing
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                Some((name, std::fs::read(entry.path()).ok()?))
            })
            .collect();
        let database = files.remove(DATABASE);

        self.replace(identifier, &Kept { files, database })
    }
}

pub fn remove(folder: &Path) {
    let _ = disk::remove_dir_all(folder);
}
