use std::collections::BTreeSet;

use astral_core::wire::kind_defaults::{kind_defaults, screen_tree};
use astral_tools_build::repo;

const SCREENS: [&str; 4] = ["apps", "web", "public", "screens"];
const PROPERTY_KINDS: [&str; 4] = ["crates", "wire", "src", "property-kinds.toml"];
const OUTPUT: [&str; 6] = [
    "apps",
    "web",
    "src",
    "playground",
    "sim",
    "phoenix-defaults.json",
];
const USAGE: &str = "usage: studio defaults [--check]";

fn tracked() -> Result<BTreeSet<String>, String> {
    let path = repo::path(&PROPERTY_KINDS);
    let source = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let table: toml::Table = toml::from_str(&source)
        .map_err(|error| format!("Failed to parse {}: {error}", path.display()))?;

    Ok(table.keys().cloned().collect())
}

fn screen_trees() -> Result<Vec<serde_json::Value>, String> {
    let directory = repo::path(&SCREENS);
    let mut paths = std::fs::read_dir(&directory)
        .map_err(|error| format!("Failed to read {}: {error}", directory.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect::<Vec<_>>();
    paths.sort();

    paths
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path)
                .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
            let screen = astral_core::wire::capture::decode(&bytes)?;

            Ok(screen_tree(&screen))
        })
        .collect()
}

pub fn generated() -> Result<String, String> {
    let defaults = kind_defaults(&screen_trees()?, &tracked()?);
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    serde::Serialize::serialize(
        &defaults,
        &mut serde_json::Serializer::with_formatter(&mut bytes, formatter),
    )
    .map_err(|error| format!("Failed to encode the Phoenix defaults: {error}"))?;
    let text = String::from_utf8(bytes)
        .map_err(|error| format!("Failed to encode the Phoenix defaults: {error}"))?;

    Ok(format!("{text}\n"))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let check = match arguments {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err(USAGE.into()),
    };
    let path = repo::path(&OUTPUT);
    let text = generated()?;

    if check {
        let current = std::fs::read_to_string(&path).unwrap_or_default();

        return if current == text {
            Ok(())
        } else {
            Err(format!(
                "{} is stale; run cargo astral studio defaults",
                repo::relative(&path)
            ))
        };
    }

    std::fs::write(&path, text)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    println!("wrote {}", repo::relative(&path));

    Ok(())
}
