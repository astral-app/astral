use serde_json::Value;

use crate::flags::Flags;

const USAGE: &str =
    "usage: astral wire-diff [--before-batch <n>] [--after-batch <n>] <before.jsonl> [after.jsonl]";

fn batch_count(text: &str) -> usize {
    astral_core::wire::replay::parse_dump(text).batches.len()
}

fn batch_flag(value: &str, fallback: usize) -> Result<usize, String> {
    if value.is_empty() {
        return Ok(fallback);
    }

    value
        .parse()
        .map_err(|_| format!("batch numbers are whole numbers, not {value}"))
}

fn describe(difference: &Value) -> String {
    let path = difference["path"].as_str().unwrap_or_default();

    match difference["change"].as_str() {
        Some("prop") => format!(
            "~ {path} {}: {} -> {}",
            difference["name"].as_str().unwrap_or_default(),
            difference["before"],
            difference["after"]
        ),
        Some("added") => format!("+ {path} ({} nodes)", difference["nodes"]),
        Some(_) | None => format!("- {path} ({} nodes)", difference["nodes"]),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("wire-diff")
        .string("before-batch", "")
        .string("after-batch", "")
        .parse(arguments)?;

    let (before_path, after_path) = match flags.rest.as_slice() {
        [single] => (single, single),
        [before, after] => (before, after),
        _ => return Err(USAGE.into()),
    };

    let before = std::fs::read_to_string(before_path)
        .map_err(|error| format!("Failed to read {before_path}: {error}"))?;
    let after = std::fs::read_to_string(after_path)
        .map_err(|error| format!("Failed to read {after_path}: {error}"))?;

    let before_default = if before_path == after_path {
        1
    } else {
        batch_count(&before)
    };

    let before_batch = batch_flag(&flags.get("before-batch"), before_default)?;
    let after_batch = batch_flag(&flags.get("after-batch"), batch_count(&after))?;
    let result = astral_core::wire::replay::diff(&before, before_batch, &after, after_batch);
    let differences = result["differences"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    for difference in &differences {
        println!("{}", describe(difference));
    }

    let suffix = if result["truncated"] == true {
        " (first 500 shown)"
    } else {
        ""
    };

    println!("{} differences{suffix}", differences.len());
    Ok(())
}
