use astral_tools_build::problems;
use astral_tools_build::repo;

const DEFAULT_LIBRARY: &str = "src/lib.rs";
const TEST: &str = "#[test]";

fn untested_folder(target: &toml::Value, default: &str) -> Option<String> {
    if target.get("test")?.as_bool()? {
        return None;
    }

    let source = target
        .get("path")
        .and_then(toml::Value::as_str)
        .unwrap_or(default);

    source
        .rsplit_once('/')
        .map(|(folder, _)| format!("{folder}/"))
}

pub fn untested_folders(manifest: &str) -> Result<Vec<String>, String> {
    let manifest: toml::Table = toml::from_str(manifest).map_err(|error| error.to_string())?;
    let programs = manifest
        .get("bin")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten();
    let mut folders: Vec<String> = manifest
        .get("lib")
        .and_then(|library| untested_folder(library, DEFAULT_LIBRARY))
        .into_iter()
        .chain(programs.filter_map(|program| untested_folder(program, "")))
        .collect();
    folders.sort();
    folders.dedup();

    Ok(folders)
}

pub fn findings(source: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with(TEST))
        .map(|(index, _)| index + 1)
        .collect()
}

pub fn check_all() -> Result<(), String> {
    let mut folders = Vec::new();

    for path in repo::tracked_files(&["crates/*Cargo.toml", "apps/*Cargo.toml"])? {
        let manifest = repo::read(&repo::path(&[&path]))?;
        let untested = untested_folders(&manifest).map_err(|error| format!("{path}: {error}"))?;
        let crate_folder = path.trim_end_matches("Cargo.toml");
        folders.extend(
            untested
                .iter()
                .map(|folder| format!("{crate_folder}{folder}")),
        );
    }

    let sources: Vec<String> = repo::tracked_files(&["crates/*.rs", "apps/*.rs"])?
        .into_iter()
        .filter(|path| folders.iter().any(|folder| path.starts_with(folder)))
        .collect();

    problems::check_files("rust unit tests", &sources, |source| {
        findings(source)
            .into_iter()
            .map(|line| {
                (
                    line,
                    "this test never runs; delete `test = false` from the crate's Cargo.toml"
                        .to_owned(),
                )
            })
            .collect()
    })
}
