//! Code that only reads what an older astral left behind is listed with the first version that no longer writes it.
//! Once enough releases have passed, lint asks for its removal.

use astral_tools_build::{problems, repo};
use serde::Deserialize;

const LIST: [&str; 3] = ["docs", "compat", "old-paths.toml"];
const VERSION_SOURCE: [&str; 3] = ["crates", "core", "Cargo.toml"];

#[derive(Debug, Deserialize)]
pub struct OldPaths {
    /// How many minor releases each path stays.
    pub releases: u32,
    pub paths: Vec<OldPath>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct OldPath {
    pub file: String,
    /// Code that only this path needs.
    pub marker: String,
    /// The first version that no longer writes what the path reads.
    pub since: String,
    pub reads: String,
}

pub fn parse(text: &str) -> Result<OldPaths, String> {
    toml::from_str(text).map_err(|error| format!("{}: {error}", LIST.join("/")))
}

fn release(version: &str) -> Option<u32> {
    let mut parts = version.split('.');
    let (major, minor) = (parts.next()?, parts.next()?);

    (major == "0").then(|| minor.parse().ok())?
}

impl OldPaths {
    /// The paths that every supported update has outgrown.
    pub fn due(&self, version: &str) -> Vec<&OldPath> {
        self.paths
            .iter()
            .filter(|path| {
                release(version)
                    .zip(release(&path.since))
                    .is_some_and(|(now, since)| now >= since + self.releases)
            })
            .collect()
    }

    /// The entries whose code is gone, or whose version can't be read.
    pub fn stale(&self, source: impl Fn(&str) -> Option<String>) -> Vec<String> {
        self.paths
            .iter()
            .filter_map(|path| {
                if release(&path.since).is_none() {
                    return Some(format!("{}: {} is no 0.x version", path.file, path.since));
                }

                let is_there = source(&path.file).is_some_and(|text| text.contains(&path.marker));

                (!is_there).then(|| {
                    format!(
                        "{}: \"{}\" is gone, so remove the entry",
                        path.file, path.marker
                    )
                })
            })
            .collect()
    }
}

fn version() -> Result<String, String> {
    let manifest: toml::Table = repo::read(&repo::path(&VERSION_SOURCE))?
        .parse()
        .map_err(|error| format!("{}: {error}", VERSION_SOURCE.join("/")))?;

    manifest["package"]["version"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("{} has no version", VERSION_SOURCE.join("/")))
}

pub fn check() -> Result<(), String> {
    let old = parse(&repo::read(&repo::path(&LIST))?)?;

    for path in old.due(&version()?) {
        println!(
            "::warning file={}::Since {} nothing writes this any more, remove it: {}",
            path.file, path.since, path.reads
        );
    }

    problems::report(
        "old paths",
        &old.stale(|file| repo::read(&repo::path(&[file])).ok()),
    )
}
