use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use astral_core::plugins::package::ApiVersion;
use astral_tools_build::git_blobs::{signed_files, text};
use astral_tools_build::{repo, signing};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{api_floor, release_dates};

pub const KEPT: usize = 3;
const MAIN: &str = "origin/main";
const COLUMN_WIDTH: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub version: String,
    pub floor: ApiVersion,
    pub commit: String,
    pub folder: String,
    pub permissions: Vec<String>,
}

#[derive(Deserialize, Default)]
struct ManifestFields {
    #[serde(default)]
    id: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    permissions: Vec<String>,
}

pub fn choose(newest_first: &[Candidate], current: ApiVersion, limit: usize) -> Vec<Candidate> {
    let mut floors = BTreeSet::new();

    newest_first
        .iter()
        .filter(|candidate| candidate.floor < current)
        .filter(|candidate| floors.insert(candidate.floor))
        .take(limit)
        .cloned()
        .collect()
}

pub fn base(identifier: &str, version: &str) -> String {
    format!("plugins/{identifier}@{version}/")
}

fn history_ref() -> &'static str {
    let known = repo::git(&["rev-parse", "--verify", "--quiet", MAIN]).is_ok();

    if known { MAIN } else { "HEAD" }
}

fn digest(bytes: &[u8]) -> String {
    astral_tools_build::hex::lower(&Sha256::digest(bytes))
}

fn candidate(
    commit: &str,
    folder: &str,
    introduced: &BTreeMap<String, ApiVersion>,
) -> Option<Candidate> {
    let files = signed_files(commit, folder)?;
    let manifest = text(commit, &format!("{folder}/manifest.toml"))?;

    if files.get("manifest.toml") != Some(&digest(manifest.as_bytes())) {
        return None;
    }

    let fields: ManifestFields = toml::from_str(&manifest).ok()?;
    let sources: Vec<String> = files
        .keys()
        .filter(|path| path.ends_with(".lua") && !path.starts_with("tests/"))
        .filter_map(|path| text(commit, &format!("{folder}/{path}")))
        .collect();
    let used =
        api_floor::floor(&sources, introduced).map_or_else(ApiVersion::default, |(floor, _)| floor);

    Some(Candidate {
        version: fields.version,
        floor: used.max(api_floor::declared(&manifest)),
        commit: commit.to_owned(),
        folder: folder.to_owned(),
        permissions: fields.permissions,
    })
}

fn history(
    folder: &str,
    introduced: &BTreeMap<String, ApiVersion>,
) -> Result<Vec<Candidate>, String> {
    let log = repo::git(&[
        "log",
        "--follow",
        "--name-only",
        "--format=commit %H",
        history_ref(),
        "--",
        &format!("{folder}/signature"),
    ])?;
    let mut seen = BTreeSet::new();

    Ok(signature_commits(&log)
        .iter()
        .filter_map(|(commit, path)| {
            let folder = path.strip_suffix("/signature")?;
            candidate(commit, folder, introduced)
        })
        .filter(|found| seen.insert(found.version.clone()))
        .collect())
}

pub fn signature_commits(log: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut commit = None;

    for line in log.lines().map(str::trim).filter(|line| !line.is_empty()) {
        match line.strip_prefix("commit ") {
            Some(hash) => commit = Some(hash.to_owned()),
            None => {
                if let Some(hash) = commit.take() {
                    found.push((hash, line.to_owned()));
                }
            }
        }
    }

    found
}

fn relative(folder: &Path) -> String {
    folder
        .strip_prefix(repo::path(&[]))
        .unwrap_or(folder)
        .to_string_lossy()
        .replace('\\', "/")
}

fn previous_table(identifier: &str, found: &Candidate) -> toml_edit::Table {
    let mut table = toml_edit::Table::new();
    table["version"] = toml_edit::value(found.version.as_str());
    table["min_api_version"] = toml_edit::value(found.floor.to_string());
    table["commit"] = toml_edit::value(found.commit.as_str());
    table["folder"] = toml_edit::value(found.folder.as_str());
    table["base"] = toml_edit::value(base(identifier, &found.version));
    table["permissions"] = toml_edit::value(permission_array(&found.permissions));
    table
}

fn permission_array(permissions: &[String]) -> toml_edit::Array {
    let mut array: toml_edit::Array = permissions.iter().map(String::as_str).collect();

    if format!("permissions = {array}").len() <= COLUMN_WIDTH {
        return array;
    }

    for value in array.iter_mut() {
        value.decor_mut().set_prefix("\n\t");
        value.decor_mut().set_suffix("");
    }

    array.set_trailing("\n");
    array.set_trailing_comma(true);
    array
}

fn write_previous(
    catalog: &str,
    chosen: &BTreeMap<String, Vec<Candidate>>,
) -> Result<String, String> {
    let mut document: toml_edit::DocumentMut = catalog
        .parse()
        .map_err(|error| format!("{}: {error}", repo::CATALOG))?;

    let Some(plugins) = document
        .get_mut("plugins")
        .and_then(toml_edit::Item::as_array_of_tables_mut)
    else {
        return Ok(catalog.to_owned());
    };

    for plugin in plugins.iter_mut() {
        let identifier = plugin
            .get("id")
            .and_then(toml_edit::Item::as_str)
            .unwrap_or_default()
            .to_owned();
        plugin.remove("previous");

        let Some(found) = chosen.get(&identifier).filter(|found| !found.is_empty()) else {
            continue;
        };

        let mut previous = toml_edit::ArrayOfTables::new();

        for entry in found {
            previous.push(previous_table(&identifier, entry));
        }

        plugin.insert("previous", toml_edit::Item::ArrayOfTables(previous));
    }

    Ok(document.to_string())
}

pub fn refresh() -> Result<(), String> {
    let introduced = api_floor::introduced_now()?;
    let mut chosen = BTreeMap::new();

    for folder in repo::plugin_folders()? {
        let manifest = repo::read(&folder.join("manifest.toml"))?;
        let fields: ManifestFields =
            toml::from_str(&manifest).map_err(|error| error.to_string())?;
        let current = api_floor::declared(&manifest);
        let older: Vec<Candidate> = history(&relative(&folder), &introduced)?
            .into_iter()
            .filter(|found| found.version != fields.version)
            .collect();
        chosen.insert(fields.id, choose(&older, current, KEPT));
    }

    let path = repo::path(&[repo::CATALOG]);
    let catalog = repo::read(&path)?;
    let updated = release_dates::write(
        &write_previous(&catalog, &chosen)?,
        &release_dates::find(history_ref())?,
    )?;

    if updated != catalog {
        std::fs::write(&path, updated).map_err(|error| format!("{}: {error}", path.display()))?;
    }

    Ok(())
}

pub fn sign(arguments: &[String]) -> Result<(), String> {
    if arguments == ["--check"] {
        return signing::verify_all();
    }

    refresh()?;
    signing::run(arguments)
}
