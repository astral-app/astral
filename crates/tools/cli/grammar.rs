use std::process::Command;

use crate::repo;

const USAGE: &str = "usage: astral grammar [--check]";
const KEPT: [&str; 4] = [
    "parser.c",
    "tree_sitter/alloc.h",
    "tree_sitter/array.h",
    "tree_sitter/parser.h",
];
const CRATE: [&str; 2] = ["crates", "tree-sitter-pluto"];
const GRAMMAR: &str = "grammar.ts";
const BUNDLED: &str = "grammar.js";
const ABI_VERSION: usize = 15;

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

fn generate(directory: &std::path::Path, output: &std::path::Path) -> Result<(), String> {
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
            .current_dir(directory),
        "bun build",
    )?;
    let mut diagnostics = Vec::new();
    tree_sitter_generate::generate_parser_in_directory(
        &scratch,
        Some(output.to_path_buf()),
        Some(&bundled),
        ABI_VERSION,
        None,
        Some("bun"),
        true,
        tree_sitter_generate::OptLevel::default(),
        &mut diagnostics,
    )
    .map_err(|error| format!("Failed to generate the Pluto parser: {error}"))
}

fn read(path: &std::path::Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("Failed to read {}: {error}", path.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let check = match arguments {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => return Err(USAGE.into()),
    };
    let directory = repo::path(&CRATE);
    let source = directory.join("src");
    let output = std::env::temp_dir().join(format!("astral-grammar-src-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output);
    generate(&directory, &output)?;
    let mut stale = Vec::new();

    for file in KEPT {
        let generated = read(&output.join(file))?;

        if check {
            if std::fs::read(source.join(file)).ok() != Some(generated) {
                stale.push(file);
            }
        } else {
            std::fs::write(source.join(file), generated)
                .map_err(|error| format!("Failed to write {file}: {error}"))?;
        }
    }

    let _ = std::fs::remove_dir_all(&output);

    if !stale.is_empty() {
        return Err(format!(
            "{} out of date with {GRAMMAR}; run cargo astral grammar",
            stale.join(", ")
        ));
    }

    if !check {
        println!("wrote {}/src", repo::relative(&directory));
    }

    Ok(())
}
