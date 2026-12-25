use std::fs;
use std::path::{Path, PathBuf};

use astral_lint::format::{format, format_to};
use astral_lint::syntax::concrete;

const CORPORA: [&str; 3] = [
    "../../packages/addons",
    "../pluto-vm/tests/scripts",
    "../pluto/tests/corpus",
];

const LUA: [&str; 2] = ["lua", "pluto"];
const NARROW: usize = 24;

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();

        if path.is_dir() {
            collect(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| LUA.iter().any(|lua| extension == *lua))
        {
            files.push(path);
        }
    }
}

fn sources() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();

    for corpus in CORPORA {
        collect(&root.join(corpus), &mut files);
    }

    files.sort();
    files
        .into_iter()
        .filter_map(|file| Some((file.clone(), fs::read_to_string(file).ok()?)))
        .collect()
}

fn with_long_keyword(source: &str) -> String {
    let mut long = String::new();
    let mut from = 0;

    for token in concrete::tokens(source) {
        if &source[token.start..token.end] == "fn" {
            long.push_str(&source[from..token.start]);
            long.push_str("function");
            from = token.end;
        }
    }

    long + &source[from..]
}

/// What the compiler makes of a source, without the lines its functions are on.
fn compiled(source: &str) -> Option<String> {
    let listing = astral_pluto::listing(with_long_keyword(source).as_bytes(), "@case").ok()?;

    Some(
        listing
            .lines()
            .map(|line| match line.split_once(" (lines ") {
                Some((name, rest)) if name.starts_with("function ") => {
                    format!("{name}{}", rest.split_once(',').map_or("", |parts| parts.1))
                }
                _ => line.to_owned(),
            })
            .collect::<Vec<String>>()
            .join("\n"),
    )
}

fn check(name: &str, layout: fn(&str) -> String) -> usize {
    let mut problems = Vec::new();
    let mut compared = 0;

    for (file, source) in sources() {
        let Some(before) = compiled(&source) else {
            continue;
        };

        let formatted = layout(&source);
        compared += 1;

        if compiled(&formatted) != Some(before) {
            problems.push(format!("{}: means something else", file.display()));
        }

        if layout(&formatted) != formatted {
            problems.push(format!("{}: changes when done again", file.display()));
        }
    }

    assert!(problems.is_empty(), "{name}:\n{}", problems.join("\n"));
    compared
}

#[test]
fn every_addon_compiles_to_the_same_code() {
    let compared = check("format", format);
    println!("{compared} files compared");
    assert!(compared > 250);
}

#[test]
fn breaking_nearly_every_line_changes_nothing_either() {
    assert!(check("narrow", |source| format_to(source, NARROW)) > 250);
}
