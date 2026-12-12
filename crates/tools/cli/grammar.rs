use std::process::Command;

use crate::repo;

const USAGE: &str = "usage: astral grammar";
const CRATE: [&str; 2] = ["crates", "tree-sitter-pluto"];
const GRAMMAR: &str = "grammar.ts";
const BUNDLED: &str = "grammar.js";

fn run_tool(command: &mut Command, name: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|error| format!("Failed to run {name}: {error}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("Failed to run {name}"))
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    if !arguments.is_empty() {
        return Err(USAGE.into());
    }

    let directory = repo::path(&CRATE);
    let scratch = std::env::temp_dir().join("astral-grammar");
    std::fs::create_dir_all(&scratch)
        .map_err(|error| format!("Failed to create {}: {error}", scratch.display()))?;
    let bundled = scratch.join(BUNDLED);

    run_tool(
        Command::new("bun")
            .args([
                "build",
                GRAMMAR,
                "--target=node",
                "--format=esm",
                "--outfile",
            ])
            .arg(&bundled)
            .current_dir(&directory),
        "bun build",
    )?;
    run_tool(
        Command::new("tree-sitter")
            .args(["generate", "--js-runtime", "bun", "--output", "src"])
            .arg(&bundled)
            .current_dir(&directory),
        "tree-sitter generate (cargo install tree-sitter-cli)",
    )?;
    println!("wrote {}/src", repo::relative(&directory));

    Ok(())
}
