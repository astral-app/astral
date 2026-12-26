use std::collections::BTreeMap;
use std::path::Path;

use astral_lsp::settings_checks;
use astral_lsp::settings_keys::Keys;
use astral_lsp::workspace::{Files, lua_files};
use astral_tools_build::{problems as report, repo};

pub fn problems(folder: &Path) -> Vec<String> {
    let unsaved = BTreeMap::new();
    let files = Files::new(&unsaved);
    let keys = Keys::of_plugin(folder, &files);

    lua_files(folder)
        .iter()
        .filter_map(|path| Some((path, files.read(path)?)))
        .flat_map(|(path, source)| {
            let name = path.strip_prefix(folder).unwrap_or(path).to_path_buf();

            let found = keys
                .problems(&source)
                .into_iter()
                .chain(settings_checks::problems(&source));

            found.map(move |problem| {
                format!("{}:{}: {}", name.display(), problem.line, problem.message)
            })
        })
        .collect()
}

pub fn check_plugins() -> Result<(), String> {
    let mut found = Vec::new();

    for folder in repo::all_plugin_folders()? {
        let relative = repo::relative(&folder);

        found.extend(
            problems(&folder)
                .into_iter()
                .map(|problem| format!("{relative}/{problem}")),
        );
    }

    report::report("setting keys", &found)
}
