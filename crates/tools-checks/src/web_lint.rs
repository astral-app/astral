use std::path::{Path, PathBuf};

use astral_tools_build::repo;

use crate::oxc_programs::{OXFMT, OXLINT, Program};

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
    write_configs(&repo::root()?)
}

pub fn effective_config(config: &str, root: &Path) -> String {
    if root.join(SHARED_CONFIG).join(VENDORED_FILES[0]).is_file() {
        return config.to_owned();
    }

    config.replace(SHARED_CONFIG, &format!("./{VENDORED_CONFIG}"))
}

fn run(program: &Program, root: &Path, options: &[&str]) -> Result<(), String> {
    let command = program.path()?;
    let mut arguments = repo::strings(options);
    arguments.extend(repo::strings(&WEB_PATHS));

    repo::run(root, &command.to_string_lossy(), &arguments)
}

fn lint(root: &Path, config: &Path) -> Result<(), String> {
    run(
        &OXLINT,
        root,
        &["--config", &config.to_string_lossy(), "--deny-warnings"],
    )
}

fn format(root: &Path, fix: bool) -> Result<(), String> {
    if fix {
        return run(&OXFMT, root, &["--config", FORMAT_CONFIG]);
    }

    run(&OXFMT, root, &["--config", FORMAT_CONFIG, "--check"])
        .map_err(|error| format!("{error}, run whizzler astral format"))
}

pub fn format_web() -> Result<(), String> {
    let root: PathBuf = repo::root()?;
    write_configs(&root)?;
    format(&root, true)
}

pub fn lint_web() -> Result<(), String> {
    let root: PathBuf = repo::root()?;
    write_configs(&root)?;
    let config = std::fs::read_to_string(root.join(LINT_CONFIG))
        .map_err(|error| format!("{LINT_CONFIG}: {error}"))?;
    let effective = root.join(EFFECTIVE_CONFIG);
    std::fs::write(&effective, effective_config(&config, &root))
        .map_err(|error| format!("{EFFECTIVE_CONFIG}: {error}"))?;
    let linted = lint(&root, &effective);
    let _ = std::fs::remove_file(&effective);

    linted?;
    format(&root, false)
}
