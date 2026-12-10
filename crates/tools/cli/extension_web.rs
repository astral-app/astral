use std::path::PathBuf;
use std::process::Command;

use crate::repo;

const EXTENSION: [&str; 4] = ["apps", "ios", "extensions", "OpenInAstral"];
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_ARTIFACT: &str = "open_in_astral_logic.wasm";
const GLUE_NAME: &str = "logic";
const STALE_OUTPUTS: [&str; 1] = ["logic.wasm"];
const BACKGROUND_STUB: &str = "importScripts('logic.js');\nconst ready = wasm_bindgen({ module_or_path: 'logic_bg.wasm' });\nbrowser.runtime.onMessage.addListener(message => ready.then(() => wasm_bindgen.on_message(message)));\n";

const POPUP_STUB: &str =
    "wasm_bindgen({ module_or_path: 'logic_bg.wasm' }).then(() => wasm_bindgen.start_popup());\n";

fn extension_path(parts: &[&str]) -> PathBuf {
    let mut path = repo::path(&EXTENSION);
    path.extend(parts);
    path
}

fn run(program: &str, arguments: &[&str], directory: &PathBuf) -> Result<(), String> {
    let status = Command::new(program)
        .args(arguments)
        .current_dir(directory)
        .status()
        .map_err(|error| {
            format!(
                "Failed to run {program} in {}: {error}",
                directory.display()
            )
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} {} failed in {}",
            arguments.join(" "),
            directory.display()
        ))
    }
}

fn write_stub(resources: &std::path::Path, name: &str, contents: &str) -> Result<(), String> {
    let path = resources.join(name);
    std::fs::write(&path, contents)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    println!("wrote {}", repo::relative(&path));

    Ok(())
}

pub fn build() -> Result<(), String> {
    let logic = extension_path(&["logic"]);
    run(
        "cargo",
        &["build", "--release", "--target", WASM_TARGET],
        &logic,
    )?;
    let built = logic
        .join("target")
        .join(WASM_TARGET)
        .join("release")
        .join(WASM_ARTIFACT);
    let resources = extension_path(&["Extension", "Resources"]);
    let built = built.to_string_lossy();
    let resources_text = resources.to_string_lossy();
    run(
        "wasm-bindgen",
        &[
            "--target",
            "no-modules",
            "--no-typescript",
            "--out-name",
            GLUE_NAME,
            "--out-dir",
            &resources_text,
            &built,
        ],
        &logic,
    )?;
    write_stub(&resources, "background.js", BACKGROUND_STUB)?;
    write_stub(&resources, "popup.js", POPUP_STUB)?;

    for stale in STALE_OUTPUTS {
        let _ = std::fs::remove_file(resources.join(stale));
    }

    let web = extension_path(&["web"]);
    run("bun", &["install", "--frozen-lockfile"], &web)?;
    run("bun", &["run", "typecheck"], &web)?;
    run("bun", &["run", "build"], &web)
}

pub fn run_command(arguments: &[String]) -> Result<(), String> {
    match arguments.first().map(String::as_str) {
        Some("build") => build(),
        _ => Err("usage: extension-web build".into()),
    }
}
