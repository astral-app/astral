use std::path::PathBuf;
use std::process::Command;

use crate::repo;
use crate::wasm_glue::{Target, generate};

const EXTENSION: [&str; 4] = ["apps", "ios", "extensions", "OpenInAstral"];
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_ARTIFACT: &str = "open_in_astral_logic.wasm";
const GLUE_NAME: &str = "logic";

pub fn extension_path(parts: &[&str]) -> PathBuf {
    let mut path = repo::path(&EXTENSION);
    path.extend(parts);
    path
}

const MANIFEST_SOURCE: &str = "manifest.toml";
const LOCALES_SOURCE: &str = "locales";

pub fn generated_manifests() -> Result<Vec<(PathBuf, String)>, String> {
    let extension = extension_path(&["Extension"]);
    let resources = extension.join("Resources");
    let mut outputs = vec![(
        resources.join("manifest.json"),
        crate::toml_json::json_from_toml(&extension.join(MANIFEST_SOURCE))?,
    )];
    let locales = extension.join(LOCALES_SOURCE);
    let entries = std::fs::read_dir(&locales)
        .map_err(|error| format!("Failed to read {}: {error}", locales.display()))?;

    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Some(locale) = path.file_stem().and_then(|stem| stem.to_str()).filter(|_| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        }) else {
            continue;
        };
        outputs.push((
            resources
                .join("_locales")
                .join(locale)
                .join("messages.json"),
            crate::toml_json::json_from_toml(&path)?,
        ));
    }

    outputs.sort();
    Ok(outputs)
}

pub fn build() -> Result<PathBuf, String> {
    crate::toml_json::write_all()?;

    let logic = extension_path(&["logic"]);
    let status = crate::repo::whizzler()
        .args(["build", "--quiet", "--release", "--target", WASM_TARGET])
        .current_dir(&logic)
        .status()
        .map_err(|error| format!("Failed to run whizzler in {}: {error}", logic.display()))?;

    if !status.success() {
        return Err(format!(
            "Failed to build the extension logic in {}",
            logic.display()
        ));
    }

    let built = logic
        .join("target")
        .join(WASM_TARGET)
        .join("release")
        .join(WASM_ARTIFACT);
    let resources = extension_path(&["Extension", "Resources"]);
    generate(&built, &resources, GLUE_NAME, Target::NoModules)?;

    Ok(resources)
}
