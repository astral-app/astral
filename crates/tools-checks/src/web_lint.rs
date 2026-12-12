use std::path::{Path, PathBuf};

use oxfmt::cli::{CliRunResult as FormatResult, WalkRunner, format_command};
use oxlint::cli::{CliRunResult as LintResult, CliRunner, lint_command};

pub const WEB_PATHS: [&str; 2] = ["apps/web", "apps/vscode"];
pub const SHARED_CONFIG: &str = "./node_modules/@marioparaschiv/oxc-config/";
pub const VENDORED_CONFIG: &str = "crates/tools-checks/oxc-config/";
pub const VENDORED_FILES: [&str; 2] = ["base.json", "jsdoc.json"];
const EFFECTIVE_CONFIG: &str = ".oxlintrc.astral.json";

pub fn effective_config(config: &str, root: &Path) -> String {
    if root.join(SHARED_CONFIG).join(VENDORED_FILES[0]).is_file() {
        return config.to_owned();
    }

    config.replace(SHARED_CONFIG, &format!("./{VENDORED_CONFIG}"))
}

fn arguments(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

fn lint(root: &Path, config: &Path) -> Result<(), String> {
    let mut wanted = arguments(&["--config", &config.to_string_lossy(), "--deny-warnings"]);
    wanted.extend(arguments(&WEB_PATHS));
    let command = lint_command()
        .run_inner(wanted.as_slice())
        .map_err(|error| format!("oxlint arguments: {error:?}"))?;
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();

    match CliRunner::new(command, None)
        .with_cwd(root.to_path_buf())
        .run(&mut stdout, &mut stderr)
    {
        LintResult::LintSucceeded => Ok(()),
        other => Err(format!("oxlint: {other:?}")),
    }
}

fn format(fix: bool) -> Result<(), String> {
    let mut wanted = arguments(&["--config", ".oxfmtrc.json"]);

    if !fix {
        wanted.push("--check".into());
    }

    wanted.extend(arguments(&WEB_PATHS));
    let command = format_command()
        .run_inner(wanted.as_slice())
        .map_err(|error| format!("oxfmt arguments: {error:?}"))?;

    match WalkRunner::new(command).run() {
        FormatResult::None | FormatResult::FormatSucceeded => Ok(()),
        other => Err(format!("oxfmt: {other:?}, run cargo astral format")),
    }
}

pub fn format_web() -> Result<(), String> {
    std::env::set_current_dir(astral_tools_build::repo::root()?)
        .map_err(|error| error.to_string())?;
    format(true)
}

pub fn lint_web() -> Result<(), String> {
    let root: PathBuf = astral_tools_build::repo::root()?;
    std::env::set_current_dir(&root).map_err(|error| error.to_string())?;
    let config = std::fs::read_to_string(root.join(".oxlintrc.json"))
        .map_err(|error| format!(".oxlintrc.json: {error}"))?;
    let effective = root.join(EFFECTIVE_CONFIG);
    std::fs::write(&effective, effective_config(&config, &root))
        .map_err(|error| format!("{EFFECTIVE_CONFIG}: {error}"))?;
    let linted = lint(&root, &effective);
    let _ = std::fs::remove_file(&effective);

    linted?;
    format(false)
}
