use std::collections::BTreeSet;

use astral_lint::modern::findings;
use astral_tools_build::repo;

const SDK_PATH: &str = "packages/sdk/library/astral.lua";

pub fn sdk_functions(sdk: &str) -> BTreeSet<String> {
    sdk.lines()
        .filter_map(|line| line.strip_prefix("function astral."))
        .filter_map(|rest| rest.split_once('('))
        .map(|(path, _)| format!("astral.{path}"))
        .collect()
}

fn plugin_scripts(folder: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut scripts: Vec<std::path::PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "lua"))
        .collect();
    scripts.sort();
    scripts
}

pub fn check_plugins() -> Result<(), String> {
    let functions = sdk_functions(&repo::read(&repo::path(&[SDK_PATH]))?);
    let mut folders = repo::plugin_folders()?;
    folders.extend(repo::internal_plugin_folders()?);
    let mut problems = Vec::new();

    for folder in folders {
        for script in plugin_scripts(&folder) {
            let source = repo::read(&script)?;

            for finding in findings(&source, &|path| functions.contains(path)) {
                problems.push(format!(
                    "{}:{}: {}",
                    repo::text(&script),
                    finding.line,
                    finding.message
                ));
            }
        }
    }

    if problems.is_empty() {
        return Ok(());
    }

    Err(format!(
        "plugin code that newer astral APIs replace:\n{}",
        problems.join("\n")
    ))
}
