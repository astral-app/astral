use std::collections::BTreeMap;
use std::path::PathBuf;

use astral_tools_build::repo;
use toml_edit::{DocumentMut, Item, Table};

const THEMES: &str = "themes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dates {
    pub added: i64,
    pub updated: i64,
}

/// Reads the times of the commits that touched a version, which git lists newest first.
pub fn from_log(log: &str) -> Option<Dates> {
    let times: Vec<i64> = log
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();

    Some(Dates {
        added: *times.iter().min()?,
        updated: *times.iter().max()?,
    })
}

fn dates(manifest: &str, reference: &str) -> Option<Dates> {
    let log = repo::git(&[
        "log",
        "--follow",
        "--format=%ct",
        "-G^version",
        reference,
        "--",
        manifest,
    ]);

    from_log(&log.ok()?)
}

fn identifier(manifest: &str) -> Option<String> {
    let document: DocumentMut = manifest.parse().ok()?;
    document.get("id")?.as_str().map(str::to_owned)
}

fn listed_folders() -> Result<Vec<(String, PathBuf)>, String> {
    let mut folders = repo::plugin_folders()?;
    folders.extend(repo::pack_folders()?);

    Ok(folders
        .into_iter()
        .filter_map(|folder| {
            let kind = folder.parent()?.file_name()?.to_str()?.to_owned();
            Some((kind, folder))
        })
        .collect())
}

fn set(entry: &mut Table, dates: Dates) {
    entry["added"] = toml_edit::value(dates.added);
    entry["updated"] = toml_edit::value(dates.updated);
}

/// Writes when each listed addon first appeared and when its version last changed.
pub fn write(catalog: &str, dates: &BTreeMap<(String, String), Dates>) -> Result<String, String> {
    let mut document: DocumentMut = catalog
        .parse()
        .map_err(|error| format!("{}: {error}", repo::CATALOG))?;

    for ((kind, identifier), found) in dates {
        let Some(entries) = document
            .get_mut(kind)
            .and_then(Item::as_array_of_tables_mut)
        else {
            continue;
        };

        entries
            .iter_mut()
            .filter(|entry| entry.get("id").and_then(Item::as_str) == Some(identifier.as_str()))
            .for_each(|entry| set(entry, *found));
    }

    Ok(document.to_string())
}

pub fn find(reference: &str) -> Result<BTreeMap<(String, String), Dates>, String> {
    let mut found = BTreeMap::new();

    for (kind, folder) in listed_folders()? {
        let path = folder.join("manifest.toml");

        if let Some(identifier) = identifier(&repo::read(&path)?)
            && let Some(dates) = dates(&repo::relative(&path), reference)
        {
            found.insert((kind, identifier), dates);
        }
    }

    let themes = repo::path(&["packages", "addons", THEMES]);

    for path in std::fs::read_dir(&themes)
        .map_err(|error| format!("{}: {error}", themes.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
    {
        if let Some(identifier) = path.file_stem().and_then(|stem| stem.to_str())
            && let Some(dates) = dates(&repo::relative(&path), reference)
        {
            found.insert((THEMES.to_owned(), identifier.to_owned()), dates);
        }
    }

    Ok(found)
}
