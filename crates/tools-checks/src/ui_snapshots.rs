use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::Value;

pub const FILE_VARIABLE: &str = "ASTRAL_SNAPSHOT_FILE";
const UPDATE_VARIABLE: &str = "ASTRAL_UPDATE_SNAPSHOTS";
const FOLDER: &str = "snapshots";
const EXTENSION: &str = "snap";
const INDENT: &str = "  ";

#[derive(serde::Deserialize)]
struct Recorded {
    name: String,
    kind: String,
    spec: Value,
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => format!("{text:?}"),
        other => other.to_string(),
    }
}

fn write_node(node: &Value, depth: usize, out: &mut String) {
    out.push_str(&INDENT.repeat(depth));
    out.push_str(node["kind"].as_str().unwrap_or("?"));

    if let Some(props) = node["props"].as_object() {
        let sorted: BTreeMap<&String, &Value> = props.iter().collect();

        for (name, value) in sorted {
            out.push(' ');
            out.push_str(name);
            out.push('=');
            out.push_str(&scalar(value));
        }
    }

    out.push('\n');

    for child in node["children"].as_array().into_iter().flatten() {
        write_node(child, depth + 1, out);
    }
}

pub fn outline(kind: &str, spec: &Value) -> Result<String, String> {
    let node = astral_core::app::phoenix_preview::node(kind, spec)?;
    let mut out = String::new();
    write_node(
        &astral_core::app::phoenix_preview::to_json(&node),
        0,
        &mut out,
    );

    Ok(out)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

fn recorded(file: &Path) -> Result<BTreeMap<String, (String, Value)>, String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut snapshots = BTreeMap::new();

    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let entry: Recorded = serde_json::from_str(line).map_err(|error| {
            format!(
                "Failed to read a UI snapshot from {}: {error}",
                file.display()
            )
        })?;

        if !valid_name(&entry.name) {
            return Err(format!(
                "UI snapshot name {:?} must be letters, digits, - or _",
                entry.name
            ));
        }

        snapshots.insert(entry.name, (entry.kind, entry.spec));
    }

    Ok(snapshots)
}

fn snapshot_path(folder: &Path, name: &str) -> PathBuf {
    folder
        .join("tests")
        .join(FOLDER)
        .join(format!("{name}.{EXTENSION}"))
}

fn first_difference(expected: &str, actual: &str) -> String {
    let line = expected
        .lines()
        .zip(actual.lines())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| expected.lines().count().min(actual.lines().count()));

    format!(
        "line {}:\n  expected: {}\n  actual:   {}",
        line + 1,
        expected.lines().nth(line).unwrap_or("<end>"),
        actual.lines().nth(line).unwrap_or("<end>")
    )
}

fn stale_snapshots(folder: &Path, drawn: &BTreeMap<String, (String, Value)>) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder.join("tests").join(FOLDER)) else {
        return Vec::new();
    };

    let mut stale: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == EXTENSION)
        })
        .filter(|path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .is_none_or(|name| !drawn.contains_key(name))
        })
        .collect();
    stale.sort();
    stale
}

pub fn check(folder: &Path, file: &Path) -> Result<(), String> {
    let update = std::env::var_os(UPDATE_VARIABLE).is_some();
    let in_ci = std::env::var_os("CI").is_some();
    let mut problems = Vec::new();
    let drawn = recorded(file)?;

    for path in stale_snapshots(folder, &drawn) {
        if update {
            std::fs::remove_file(&path)
                .map_err(|error| format!("Failed to remove {}: {error}", path.display()))?;
            println!("removed stale UI snapshot {}", path.display());
        } else {
            problems.push(format!(
                "{} was not drawn by this run; every snapshot needs a fresh frame, rerun with {UPDATE_VARIABLE}=1 to remove it",
                path.display()
            ));
        }
    }

    for (name, (kind, spec)) in drawn {
        let actual = outline(&kind, &spec)?;
        let path = snapshot_path(folder, &name);
        let expected = std::fs::read_to_string(&path).ok();
        let missing = expected.is_none();

        match expected {
            Some(expected) if expected == actual => {}
            _ if update || missing && !in_ci => {
                std::fs::create_dir_all(path.parent().unwrap_or(folder))
                    .map_err(|error| format!("Failed to create {}: {error}", path.display()))?;
                std::fs::write(&path, &actual)
                    .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
                println!("wrote UI snapshot {}", path.display());
            }
            Some(expected) => problems.push(format!(
                "{} changed at {}; rerun with {UPDATE_VARIABLE}=1 if the change is intended",
                path.display(),
                first_difference(&expected, &actual)
            )),
            None => problems.push(format!("{} is missing", path.display())),
        }
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
