//! Small addons that show the parts of the API no shipped addon uses, so each part is run somewhere.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use astral_tools_build::repo;
use serde::Deserialize;

pub const FOLDER: [&str; 3] = ["packages", "sdk", "examples"];
const SDK: [&str; 4] = ["packages", "sdk", "library", "astral.lua"];
const PERMISSIONS: [&str; 3] = ["packages", "sdk", "permissions.toml"];
const ADDONS: &str = "packages/addons/*.lua";
const NAMESPACE: &str = "astral.";
const PERMISSIONS_KEY: &str = "permissions";
const INTERNAL_ONLY: [&str; 1] = ["astral.client.network_recording"];

#[derive(Deserialize)]
struct Permissions {
    permissions: BTreeMap<String, String>,
}

/// The example addons, without what they add to their manifests.
pub fn files() -> Result<Vec<PathBuf>, String> {
    let folder = repo::path(&FOLDER);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    files.sort();

    Ok(files)
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether `source` names something, and not only a longer name that contains it.
fn names(source: &str, wanted: &str) -> bool {
    source.match_indices(wanted).any(|(at, _)| {
        let before = at.checked_sub(1).map(|index| source.as_bytes()[index]);
        let after = source.as_bytes().get(at + wanted.len());

        !before.is_some_and(is_word) && !after.copied().is_some_and(is_word)
    })
}

/// Whether an addon calls an API function by its whole name or through a local for its group.
fn uses(source: &str, function: &str) -> bool {
    let mut parts = function.rsplitn(3, '.');

    let grouped = match (parts.next(), parts.next(), parts.next()) {
        (Some(name), Some(group), Some(_)) => names(source, &format!("{group}.{name}")),
        _ => false,
    };

    grouped || names(source, function)
}

fn functions(sdk: &str) -> BTreeSet<&str> {
    sdk.lines()
        .filter_map(|line| line.strip_prefix("function "))
        .filter_map(|rest| rest.split('(').next())
        .filter(|name| name.starts_with(NAMESPACE) && !name.contains(':'))
        .collect()
}

/// The API functions that neither a shipped addon nor an example uses.
pub fn unshown<'s>(sdk: &'s str, sources: &[String]) -> Vec<&'s str> {
    functions(sdk)
        .into_iter()
        .filter(|function| !INTERNAL_ONLY.contains(function))
        .filter(|function| !sources.iter().any(|source| uses(source, function)))
        .collect()
}

pub fn check() -> Result<(), String> {
    let sdk = repo::read(&repo::path(&SDK))?;
    let addons = repo::tracked_files(&[ADDONS])?;
    let mut sources = Vec::new();

    for file in addons.iter().filter(|file| !file.contains("/tests/")) {
        sources.push(repo::read(&repo::path(&[file]))?);
    }

    for file in files()? {
        sources.push(repo::read(&file)?);
    }

    let unshown = unshown(&sdk, &sources);

    if unshown.is_empty() {
        return Ok(());
    }

    Err(format!(
        "no addon uses {}; show it in {}, which the tests run",
        unshown.join(", "),
        FOLDER.join("/")
    ))
}

fn manifest(name: &str, source: &str, extra: &str) -> Result<String, String> {
    let known: Permissions = toml::from_str(&repo::read(&repo::path(&PERMISSIONS))?)
        .map_err(|error| error.to_string())?;
    let mut extra: toml::Table = toml::from_str(extra).map_err(|error| error.to_string())?;
    let mut wanted: BTreeSet<String> = known
        .permissions
        .into_iter()
        .filter(|(member, _)| names(source, member))
        .map(|(_, permission)| permission)
        .collect();

    if let Some(more) = extra
        .remove(PERMISSIONS_KEY)
        .and_then(|more| more.try_into::<Vec<String>>().ok())
    {
        wanted.extend(more);
    }

    let mut manifest = toml::toml! {
        schema = 1
        description = "Shows a part of the API."
        version = "1.0.0"
        main = "main.lua"
        network_hosts = ["example.com"]

        [[authors]]
        name = "astral"
        id = "1"
    };
    manifest.insert("id".into(), id_of(name).into());
    manifest.insert("name".into(), name.into());
    manifest.insert(
        PERMISSIONS_KEY.into(),
        wanted.into_iter().collect::<Vec<_>>().into(),
    );
    manifest.extend(extra);

    toml::to_string(&manifest).map_err(|error| error.to_string())
}

/// The id of an example: an addon's id may not hold the underscores its file name has.
fn id_of(name: &str) -> String {
    format!("example.{}", name.replace('_', "-"))
}

/// Puts every example into `plugins` as an addon of its own, and answers with their ids.
pub fn install(plugins: &Path) -> Result<Vec<String>, String> {
    let mut installed = Vec::new();

    for file in files()? {
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        let source = repo::read(&file)?;
        let extra = file.with_extension("toml");

        let extra = if extra.exists() {
            repo::read(&extra)?
        } else {
            String::new()
        };

        let folder = plugins.join(format!("example-{name}"));
        let manifest =
            manifest(&name, &source, &extra).map_err(|error| format!("{name}: {error}"))?;

        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(folder.join("manifest.toml"), manifest))
            .and_then(|()| std::fs::write(folder.join("main.lua"), source))
            .map_err(|error| format!("{}: {error}", folder.display()))?;
        installed.push(id_of(&name));
    }

    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_example_gets_an_id_that_loads() {
        assert_eq!(id_of("on_device"), "example.on-device");
    }

    const SDK: &str = "function astral.files.info(name) end\nfunction astral.files.usage() end\nfunction astral.supports(path) end\n";

    #[test]
    fn a_function_is_shown_when_any_source_calls_it() {
        assert_eq!(
            unshown(SDK, &["local files = astral.files files.info('a')".into()]),
            ["astral.files.usage", "astral.supports"]
        );
        assert_eq!(
            unshown(SDK, &["astral.files.usages() astral.supports('a')".into()]),
            ["astral.files.info", "astral.files.usage"]
        );
    }
}
