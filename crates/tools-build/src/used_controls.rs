use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::controls;
use crate::files;
use crate::repo;

const LITERAL: &str = r#"["']([a-z_]+\.[a-z_.:-]+)"#;
const TESTS: &str = "tests";
const OWN_SOURCES: [&str; 3] = ["crates/core/src", "crates/lua/src", "crates/wire/src"];
const ACCEPTED: &str = include_str!("../compat-controls.toml");

#[derive(Deserialize)]
struct Accepted {
    accepted: BTreeSet<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Baseline {
    #[serde(default)]
    used_controls: Vec<String>,
}

pub fn used_in(source: &str) -> BTreeSet<String> {
    let literal = regex::Regex::new(LITERAL).expect("valid pattern");

    literal
        .captures_iter(source)
        .filter_map(|found| found.get(1)?.as_str().split_inclusive(':').next())
        .filter(|name| controls::is_control(name))
        .map(str::to_owned)
        .collect()
}

pub fn used() -> Result<BTreeSet<String>, String> {
    let own = OWN_SOURCES.iter().map(|folder| repo::path(&[folder]));
    let folders: Vec<PathBuf> = repo::all_plugin_folders()?.into_iter().chain(own).collect();
    let mut used = BTreeSet::new();
    let mut failure = None;

    for folder in folders {
        files::walk(&folder, &|path: &Path| path.ends_with(TESTS), &mut |path| {
            let source = path
                .extension()
                .is_some_and(|extension| extension == "lua" || extension == "rs");

            if !source {
                return;
            }

            match repo::read(path) {
                Ok(source) => used.extend(used_in(&source)),
                Err(error) => failure = Some(error),
            }
        });
    }

    failure.map_or(Ok(used), Err)
}

pub fn held(phoenix: &[u8], used: &BTreeSet<String>) -> Vec<String> {
    used.iter()
        .filter(|name| memchr::memmem::find(phoenix, name.as_bytes()).is_some())
        .cloned()
        .collect()
}

pub fn baseline(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| toml::from_str::<Baseline>(&text).ok())
        .unwrap_or_default()
        .used_controls
}

pub fn lost(before: &[String], used: &BTreeSet<String>, held: &[String]) -> Vec<String> {
    let accepted = toml::from_str::<Accepted>(ACCEPTED)
        .map(|listed| listed.accepted)
        .unwrap_or_default();

    before
        .iter()
        .filter(|name| used.contains(*name) && !held.contains(name) && !accepted.contains(*name))
        .cloned()
        .collect()
}

pub fn report(lost: &[String]) -> String {
    if lost.is_empty() {
        return String::new();
    }

    format!(
        "\nastral or an addon uses these screen element names, and this build no longer has them: `{}`. Move the users to names this build has, or list a name in `crates/tools-build/compat-controls.toml` when losing it is fine.\n",
        lost.join("`, `")
    )
}
