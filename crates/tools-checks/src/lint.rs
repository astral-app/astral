use crate::workflows;
use astral_core::lua::compiler;
use astral_start::rust;
use astral_tools_build::flags::Flags;
use astral_tools_build::repo::{self, strings};

pub const PLUTO_PATHS: [&str; 4] = [
    "packages/addons/plugins",
    "packages/addons/internal",
    "crates/lua/src",
    "crates/core/tests",
];

pub const KEYWORD_PATHS: [&str; 2] = ["crates/tools/templates", "crates/studio/lua"];

const SHORTER: &str = "--shorter";
const PLUGIN_FOLDER: &str = "packages/addons/";
const TESTS_FOLDER: &str = "/tests/";

pub fn taplo(arguments: &[String]) -> Result<(), String> {
    repo::run_with_env(
        &repo::path(&[]),
        &[("RUST_LOG", "warn")],
        "taplo",
        arguments,
    )
}

pub fn typos(files: &[String]) -> Result<(), String> {
    let mut arguments = strings(&["--format", "brief"]);

    if !files.is_empty() {
        arguments.push("--force-exclude".to_owned());
        arguments.extend(files.iter().cloned());
    }

    repo::run(&repo::path(&[]), "typos", &arguments)
}

pub fn typecheck_lua() -> Result<(), String> {
    let files: Vec<String> = pluto_files()?
        .into_iter()
        .filter(|file| file.starts_with("packages/addons/") && !file.contains("/tests/"))
        .collect();

    crate::lsp::check_errors(&files)
}

pub const PARTS: [&str; 4] = ["rust", "lua", "native", "web"];

pub fn wanted_parts(only: &str) -> Result<Vec<&'static str>, String> {
    if only.is_empty() {
        return Ok(PARTS.to_vec());
    }

    let parts: Vec<&'static str> = PARTS
        .iter()
        .copied()
        .filter(|part| only.split(',').any(|wanted| wanted == *part))
        .collect();

    if parts.len() != only.split(',').count() {
        return Err(format!("--only takes {}", PARTS.join(", ")));
    }

    Ok(parts)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("lint")
        .string("only", "")
        .parse(arguments)?
        .nothing_else()?;
    let parts = wanted_parts(&flags.get("only"))?;

    if parts.contains(&"lua") {
        lint_lua()?;
    }

    if parts.contains(&"rust") {
        rust::lint()?;
    }

    if parts.contains(&"web") {
        crate::web_lint::lint_web()?;
    }

    Ok(())
}

pub fn keyword_files() -> Result<Vec<String>, String> {
    let mut files = pluto_files()?;

    for directory in KEYWORD_PATHS {
        collect_lua(&repo::path(&[directory]), &mut files)?;
    }

    files.sort();
    Ok(files)
}

pub fn pluto_files() -> Result<Vec<String>, String> {
    let mut files = Vec::new();

    for directory in PLUTO_PATHS {
        collect_lua(&repo::path(&[directory]), &mut files)?;
    }

    files.sort();
    Ok(files)
}

fn collect_lua(directory: &std::path::Path, files: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect_lua(&path, files)?;
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            files.push(repo::text(&path));
        }
    }

    Ok(())
}

/// The folder with the manifest of the addon that a file belongs to.
fn addon_folder(file: &str) -> Option<std::path::PathBuf> {
    repo::path(&[file])
        .ancestors()
        .skip(1)
        .find(|folder| folder.join("manifest.toml").is_file())
        .map(std::path::Path::to_owned)
}

fn impossible_values(source: &[u8], file: &str) -> Vec<String> {
    astral_lint::impossible::findings(&String::from_utf8_lossy(source))
        .into_iter()
        .map(|finding| format!("{file}:{}: {}", finding.line, finding.message))
        .collect()
}

fn compile_problems(source: &[u8], file: &str) -> Vec<String> {
    let is_addon_code = file.contains(PLUGIN_FOLDER) && !file.contains(TESTS_FOLDER);
    let globals = is_addon_code.then(compiler::addon_globals);

    match compiler::warnings(source, &format!("@{file}"), globals) {
        Ok(warnings) => impossible_values(source, file)
            .into_iter()
            .chain(warnings.iter().map(|warning| {
                format!(
                    "{file}:{}: {} [{}]",
                    warning.line,
                    warning.message,
                    warning.kind.name()
                )
            }))
            .collect(),
        Err(error) => vec![error.to_string()],
    }
}

pub fn check_pluto(files: &[String]) -> Result<(), String> {
    let mut problems = std::collections::BTreeSet::new();

    for file in files {
        let path = repo::path(&[file]);
        let text = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let check = || compile_problems(&text, file);

        problems.extend(match addon_folder(file) {
            Some(folder) => compiler::from_folder(&folder, check),
            None => check(),
        });
    }

    if problems.is_empty() {
        return Ok(());
    }

    let report: Vec<String> = problems.into_iter().collect();
    Err(format!("pluto:\n{}", report.join("\n")))
}

fn lint_lua() -> Result<(), String> {
    crate::lua_format::check(&crate::lua_format::sdk_files()?)?;
    taplo(&strings(&["lint"]))?;
    taplo(&strings(&["format", "--check"]))?;
    typos(&[])?;
    crate::toml_tables::check(&crate::toml_tables::tracked_files()?)?;
    crate::json_files::check(&crate::json_files::tracked_files()?)?;
    check_pluto(&pluto_files()?)?;
    crate::lua_keywords::check(&keyword_files()?)?;
    typecheck_lua()?;
    crate::lua_enums::check_plugins()?;
    crate::api_examples::check()?;
    crate::api_floor::check_plugins()?;
    crate::lua_permissions::check_plugins()?;
    crate::setting_keys::check_plugins()?;
    crate::lua_icons::check_plugins()?;
    crate::lua_strings::check_plugins()?;
    crate::lua_modern::check_plugins()?;
    crate::lua_hot_paths::check_plugins()?;
    crate::examples::check_docs()?;
    crate::old_paths::check()?;
    crate::addon_manifests::check()?;
    crate::lua_enums::sync_sdk(true)?;
    crate::phoenix_props::run(true)?;
    crate::sdk_wit::run(true)?;
    crate::introduced::run(true)?;
    workflows::lint_all()
}

pub fn format(paths: &[String]) -> Result<(), String> {
    if let Some((_, paths)) = paths.split_first().filter(|(flag, _)| *flag == SHORTER) {
        return crate::lua_format::shorten(paths);
    }

    if !paths.is_empty() {
        return crate::lua_format::lay_out(paths);
    }

    astral_tools_build::toml_json::write_all()?;
    crate::lua_format::fix(&crate::lua_format::sdk_files()?)?;
    crate::toml_tables::fix(&crate::toml_tables::tracked_files()?)?;
    taplo(&strings(&["format"]))?;
    crate::lua_keywords::fix_files(&keyword_files()?)?;
    repo::run(&repo::path(&[]), "cargo", &strings(&["fmt", "--all"]))?;
    crate::web_lint::format_web()?;
    workflows::format_all()
}
