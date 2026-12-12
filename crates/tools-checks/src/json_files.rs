use astral_tools_build::repo;

const ALLOWED: [&str; 16] = [
    "package.json",
    "tsconfig.json",
    ".oxlintrc.json",
    ".oxfmtrc.json",
    ".mcp.json",
    "meta.json",
    "apps/web/public/discord-assets/lottie/",
    "apps/web/drizzle/",
    "apps/web/src/playground/sim/phoenix-defaults.json",
    "apps/vscode/",
    "apps/ios/extensions/OpenInAstral/Extension/Resources/",
    "apps/ios/extensions/OpenInAstral/web/",
    "crates/core/tests/data/sigstore/",
    "crates/tools/tests/fixtures/",
    "crates/tools-checks/oxc-config/",
    "crates/tree-sitter-pluto/src/",
];

fn allowed(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);

    ALLOWED.iter().any(|entry| {
        if entry.ends_with('/') {
            file.starts_with(entry)
        } else {
            name == *entry || file == *entry
        }
    })
}

pub fn problems(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|file| file.ends_with(".json") && !allowed(file))
        .map(|file| format!("{file}: write configuration and data as TOML; JSON is only for formats other tools require"))
        .collect()
}

pub fn check(files: &[String]) -> Result<(), String> {
    let found = problems(files);

    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("\n"))
    }
}

pub fn tracked_files() -> Result<Vec<String>, String> {
    repo::tracked_files(&["*.json"])
}
