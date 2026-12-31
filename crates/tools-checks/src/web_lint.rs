use std::path::{Path, PathBuf};

use oxfmt::cli::{CliRunResult as FormatResult, WalkRunner, format_command};
use oxlint::cli::{CliRunResult as LintResult, CliRunner, lint_command};

pub const WEB_PATHS: [&str; 2] = ["apps/web", "apps/vscode"];
pub const SHARED_CONFIG: &str = "./node_modules/@marioparaschiv/oxc-config/";
pub const VENDORED_CONFIG: &str = "crates/tools-checks/oxc-config/";
pub const VENDORED_FILES: [&str; 2] = ["base.json", "jsdoc.json"];
const EFFECTIVE_CONFIG: &str = ".oxlintrc.astral.json";
pub const SOURCE: &str = "oxc.toml";
pub const LINT_CONFIG: &str = ".oxlintrc.json";
pub const FORMAT_CONFIG: &str = ".oxfmtrc.json";
const RULE_OPTIONS: &str = "rule_options";

fn rendered(table: &toml::Table, section: &str, schema: &str) -> Result<String, String> {
    let settings = table
        .get(section)
        .and_then(toml::Value::as_table)
        .ok_or_else(|| format!("{SOURCE}: missing [{section}]"))?;
    let mut object = serde_json::Map::new();
    object.insert("$schema".into(), schema.into());
    let mut value = serde_json::to_value(settings).map_err(|error| format!("{SOURCE}: {error}"))?;
    merge_rule_options(&mut value);

    if let serde_json::Value::Object(entries) = value {
        object.extend(entries);
    }

    serde_json::to_string_pretty(&object).map_err(|error| format!("{SOURCE}: {error}"))
}

fn merge_rule_options(value: &mut serde_json::Value) {
    let Some(options) = value
        .as_object_mut()
        .and_then(|object| object.remove(RULE_OPTIONS))
    else {
        return;
    };
    let Some(rules) = value
        .get_mut("rules")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };

    for (rule, option) in options.as_object().into_iter().flatten() {
        if let Some(severity) = rules.get(rule).cloned() {
            rules.insert(rule.clone(), serde_json::json!([severity, option]));
        }
    }
}

pub fn configs(source: &str) -> Result<(String, String), String> {
    let table: toml::Table =
        toml::from_str(source).map_err(|error| format!("{SOURCE}: {error}"))?;
    let lint = rendered(
        &table,
        "lint",
        "./node_modules/oxlint/configuration_schema.json",
    )?;
    let format = rendered(
        &table,
        "format",
        "./node_modules/oxfmt/configuration_schema.json",
    )?;
    Ok((lint, format))
}

pub fn write_configs(root: &Path) -> Result<(), String> {
    let source =
        std::fs::read_to_string(root.join(SOURCE)).map_err(|error| format!("{SOURCE}: {error}"))?;
    let (lint, format) = configs(&source)?;

    for (name, text) in [(LINT_CONFIG, lint), (FORMAT_CONFIG, format)] {
        if std::fs::read_to_string(root.join(name)).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(root.join(name), text).map_err(|error| format!("{name}: {error}"))?;
        }
    }

    Ok(())
}

pub fn write_configs_command(_arguments: &[String]) -> Result<(), String> {
    write_configs(&astral_tools_build::repo::root()?)
}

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
    let mut wanted = arguments(&["--config", FORMAT_CONFIG]);

    if !fix {
        wanted.push("--check".into());
    }

    wanted.extend(arguments(&WEB_PATHS));
    let command = format_command()
        .run_inner(wanted.as_slice())
        .map_err(|error| format!("oxfmt arguments: {error:?}"))?;

    match WalkRunner::new(command).run() {
        FormatResult::None | FormatResult::FormatSucceeded => Ok(()),
        other => Err(format!("oxfmt: {other:?}, run whizzler astral format")),
    }
}

pub fn format_web() -> Result<(), String> {
    let root: PathBuf = astral_tools_build::repo::root()?;
    std::env::set_current_dir(&root).map_err(|error| error.to_string())?;
    write_configs(&root)?;
    format(true)
}

pub fn lint_web() -> Result<(), String> {
    let root: PathBuf = astral_tools_build::repo::root()?;
    std::env::set_current_dir(&root).map_err(|error| error.to_string())?;
    write_configs(&root)?;
    let config = std::fs::read_to_string(root.join(LINT_CONFIG))
        .map_err(|error| format!("{LINT_CONFIG}: {error}"))?;
    let effective = root.join(EFFECTIVE_CONFIG);
    std::fs::write(&effective, effective_config(&config, &root))
        .map_err(|error| format!("{EFFECTIVE_CONFIG}: {error}"))?;
    let linted = lint(&root, &effective);
    let _ = std::fs::remove_file(&effective);

    linted?;
    format(false)
}
