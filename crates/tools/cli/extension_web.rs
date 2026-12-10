use std::path::PathBuf;
use std::process::Command;

use crate::repo;

const EXTENSION: [&str; 4] = ["packages", "ios", "extensions", "OpenInAstral"];
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_ARTIFACT: &str = "open_in_astral_logic.wasm";
const WASM_OUTPUT: &str = "logic.wasm";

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
    let output = extension_path(&["Extension", "Resources", WASM_OUTPUT]);
    std::fs::copy(&built, &output)
        .map_err(|error| format!("Failed to copy {}: {error}", built.display()))?;
    println!("wrote {}", repo::relative(&output));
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
