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

pub fn build() -> Result<PathBuf, String> {
    let logic = extension_path(&["logic"]);
    let status = Command::new("cargo")
        .args(["build", "--quiet", "--release", "--target", WASM_TARGET])
        .current_dir(&logic)
        .status()
        .map_err(|error| format!("Failed to run cargo in {}: {error}", logic.display()))?;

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
