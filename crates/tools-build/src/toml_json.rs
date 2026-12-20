use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::repo;

const VSCODE_MANIFEST: [&str; 3] = ["apps", "vscode", "package.json"];
const VSCODE_CONTRIBUTES: [&str; 3] = ["apps", "vscode", "contributes.toml"];
const VSCODE_GRAMMAR: [&str; 4] = ["apps", "vscode", "syntaxes", "pluto.injection.toml"];

pub fn value_from_toml(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn pretty(value: &Value, path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    serde::Serialize::serialize(value, &mut serializer)
        .map_err(|error| format!("Failed to write JSON for {}: {error}", path.display()))?;
    let mut json = String::from_utf8(bytes)
        .map_err(|error| format!("JSON for {} is not UTF-8: {error}", path.display()))?;
    json.push('\n');
    Ok(json)
}

pub fn json_from_toml(path: &Path) -> Result<String, String> {
    pretty(&value_from_toml(path)?, path)
}

fn vscode_manifest() -> Result<(PathBuf, String), String> {
    let path = repo::path(&VSCODE_MANIFEST);
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let mut manifest: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    manifest["contributes"] = value_from_toml(&repo::path(&VSCODE_CONTRIBUTES))?;
    let json = pretty(&manifest, &path)?;
    Ok((path, json))
}

fn vscode_grammar() -> Result<(PathBuf, String), String> {
    let source = repo::path(&VSCODE_GRAMMAR);
    Ok((source.with_extension("json"), json_from_toml(&source)?))
}

pub fn generated() -> Result<Vec<(PathBuf, String)>, String> {
    let mut outputs = crate::extension_logic::generated_manifests()?;
    outputs.push(vscode_manifest()?);
    outputs.push(vscode_grammar()?);
    Ok(outputs)
}

pub fn write_all() -> Result<(), String> {
    for (path, json) in generated()? {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
        }
        std::fs::write(&path, json)
            .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    }

    Ok(())
}
