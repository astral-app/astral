use astral_pluto_vm::pattern::examples;
use serde_json::{Value, json};

use crate::infer::{PatternUse, ReadModule, infer};

const NO_CATCH: &str = "No example: this pattern is too unusual to make a text for it.";
const NO_MISS: &str = "No near miss: every text one character away is caught too.";

/// The search pattern written at `offset`, or the one that the name there holds.
pub fn pattern_at(text: &str, offset: usize, modules: ReadModule) -> Option<PatternUse> {
    infer(text, modules)
        .patterns
        .into_iter()
        .filter(|used| used.span.contains(offset))
        .min_by_key(|used| used.span.end - used.span.start)
}

/// What a pattern catches and what it only just misses, as the editor shows it.
pub fn shown(used: &PatternUse) -> Option<Value> {
    let found = examples(&used.searched()).ok()?;

    let note = if found.catches.is_empty() {
        Some(NO_CATCH)
    } else if found.misses.is_empty() {
        Some(NO_MISS)
    } else {
        None
    };

    Some(json!({
        "pattern": used.pattern,
        "catches": found.catches,
        "misses": found.misses,
        "note": note,
    }))
}

fn listed(title: &str, texts: &Value) -> Option<String> {
    let texts: Vec<String> = texts
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(|text| format!("- {}", json!(text)))
        .collect();

    (!texts.is_empty()).then(|| format!("{title}\n\n```text\n{}\n```", texts.join("\n")))
}

/// The same as text, for editors that only show text on hover.
pub fn described(used: &PatternUse) -> Option<String> {
    let shown = shown(used)?;
    let parts: Vec<String> = [
        listed("Catches", &shown["catches"]),
        listed("Just misses", &shown["misses"]),
        shown["note"].as_str().map(str::to_owned),
    ]
    .into_iter()
    .flatten()
    .collect();

    Some(parts.join("\n\n"))
}
