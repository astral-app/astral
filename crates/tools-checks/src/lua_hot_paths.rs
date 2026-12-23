use std::path::Path;

use astral_lint::hot_path;
use astral_lsp::workspace::{module_file, plugin_root};
use astral_tools_build::{problems, repo};

fn findings(path: &Path, source: &str) -> Vec<(usize, String)> {
    let root = plugin_root(path);
    let modules =
        |module: &str| std::fs::read_to_string(module_file(root.as_deref()?, module)).ok();

    hot_path::findings_with(source, &modules)
        .iter()
        .map(hot_path::problem)
        .map(|problem| (problem.line, problem.message))
        .collect()
}

pub fn check(files: &[String]) -> Result<(), String> {
    let mut problems = Vec::new();

    for file in files {
        let path = repo::path(&[file]);
        let source = repo::read(&path)?;
        problems.extend(
            findings(&path, &source)
                .into_iter()
                .map(|(line, message)| format!("{file}:{line}: {message}")),
        );
    }

    problems::report("lua hot paths", &problems)
}

pub fn check_plugins() -> Result<(), String> {
    check(&astral_tools_build::repo::tracked_files(&[
        "packages/addons/plugins/*.lua",
        "packages/addons/internal/*.lua",
    ])?)
}
