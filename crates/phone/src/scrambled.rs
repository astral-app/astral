use std::collections::BTreeSet;

use astral_core::wire::provenance;
use astral_text::{as_shown, isolated};
use serde::Serialize;
use serde_json::{Value, json};

const SAMPLE_NAME: &str = "דנה כהן";
const SHORTEST_NAME: usize = 2;
const ISOLATES: [char; 4] = ['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'];

#[derive(Debug, PartialEq, Serialize)]
pub struct Scrambled {
    pub node: i64,
    pub addon: String,
    pub offset: Option<usize>,
    pub text: String,
    pub shown: String,
    pub meant: String,
}

struct Source {
    addon: String,
    offset: Option<usize>,
}

fn text_of(props: &Value) -> String {
    match props["spans"].as_array() {
        Some(spans) if !spans.is_empty() => spans
            .iter()
            .filter_map(|span| span["text"].as_str())
            .collect(),
        _ => props["text"].as_str().unwrap_or_default().to_owned(),
    }
}

fn source_of(node: &Value, text: &str) -> Option<Source> {
    let id = i32::try_from(node["id"].as_i64()?).ok()?;

    provenance::claims_on(id)
        .into_iter()
        .rev()
        .find(|claim| claim.place.is_some())
        .or_else(|| provenance::who_answered(&json!(text)))
        .map(|claim| Source {
            addon: claim.owner,
            offset: claim.place,
        })
}

fn order_of(text: &str) -> String {
    as_shown(text)
        .chars()
        .filter(|character| !ISOLATES.contains(character))
        .collect()
}

pub fn with_sample_name(text: &str, name: &str) -> Option<(String, String)> {
    if text.trim() == name || !text.contains(name) {
        return None;
    }

    let shown = text.replace(name, SAMPLE_NAME);
    let meant = text.replace(name, &isolated(SAMPLE_NAME));

    (order_of(&shown) != order_of(&meant)).then_some((shown, meant))
}

fn visit(
    node: &Value,
    names: &BTreeSet<String>,
    above: Option<&Source>,
    found: &mut Vec<Scrambled>,
) {
    let text = text_of(&node["props"]);
    let own = source_of(node, &text);
    let source = own.as_ref().or(above);

    if node["kind"] == "text"
        && let Some(source) = source
        && let Some((shown, meant)) = names
            .iter()
            .rev()
            .find_map(|name| with_sample_name(&text, name))
    {
        found.push(Scrambled {
            node: node["id"].as_i64().unwrap_or_default(),
            addon: source.addon.clone(),
            offset: source.offset,
            text,
            shown,
            meant,
        });
    }

    let inherited = source.filter(|source| source.offset.is_some());

    for child in node["children"].as_array().into_iter().flatten() {
        visit(child, names, inherited, found);
    }
}

pub fn scrambled(tree: &Value, names: &BTreeSet<String>) -> Vec<Scrambled> {
    let mut found = Vec::new();
    visit(tree, names, None, &mut found);

    found
}

pub fn long_enough(name: &str) -> bool {
    name.chars().count() >= SHORTEST_NAME
}
