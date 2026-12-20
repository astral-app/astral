use std::collections::BTreeSet;
use std::path::Path;

use astral_tools_build::repo;

const FILE: &str = "settings.toml";
const KINDS: [&str; 6] = ["switch", "choice", "number", "text", "color", "notice"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub kind: String,
    pub texts: Vec<String>,
    pub default: Option<toml::Value>,
    pub choices: Vec<String>,
}

fn text_of(table: &toml::Table, field: &str) -> Option<String> {
    table
        .get(field)
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
}

fn entry(table: &toml::Table) -> Entry {
    let choices: Vec<&toml::Table> = table
        .get("choices")
        .and_then(toml::Value::as_array)
        .map(|list| list.iter().filter_map(toml::Value::as_table).collect())
        .unwrap_or_default();
    let texts = ["title", "subtitle", "section"]
        .iter()
        .filter_map(|field| text_of(table, field))
        .chain(choices.iter().flat_map(|choice| {
            ["title", "subtitle"]
                .iter()
                .filter_map(|field| text_of(choice, field))
        }))
        .collect();

    Entry {
        key: text_of(table, "key").unwrap_or_default(),
        kind: text_of(table, "type").unwrap_or_default(),
        texts,
        default: table.get("default").cloned(),
        choices: choices
            .iter()
            .filter_map(|choice| text_of(choice, "value"))
            .collect(),
    }
}

pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let table: toml::Table = text.parse().map_err(|error| format!("{FILE}: {error}"))?;

    Ok(table
        .get("setting")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(toml::Value::as_table)
                .map(entry)
                .collect()
        })
        .unwrap_or_default())
}

pub fn read(folder: &Path) -> Result<Option<Vec<Entry>>, String> {
    let path = folder.join(FILE);
    let mut entries = if path.is_file() {
        parse(&repo::read(&path)?)?
    } else {
        Vec::new()
    };
    let main = folder.join("main.lua");

    if main.is_file() {
        let annotated = astral_core::lua::plugins::package::annotated_settings(&repo::read(&main)?)
            .map_err(|error| format!("main.lua: {error}"))?;
        entries.extend(
            annotated
                .iter()
                .filter_map(toml::Value::as_table)
                .map(entry),
        );
    }

    Ok((!entries.is_empty() || path.is_file()).then_some(entries))
}

fn default_problem(entry: &Entry) -> Option<String> {
    let default = entry.default.as_ref()?;

    let fits = match entry.kind.as_str() {
        "switch" => default.is_bool(),
        "number" => default.is_integer() || default.is_float(),
        "choice" => default
            .as_str()
            .is_some_and(|value| entry.choices.iter().any(|choice| choice == value)),
        "text" | "color" => default.is_str(),
        _ => false,
    };

    (!fits).then(|| {
        format!(
            "setting '{}' has a default that does not fit a {}",
            entry.key, entry.kind
        )
    })
}

pub fn problems(entries: &[Entry], strings: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut keys = BTreeSet::new();

    for entry in entries {
        if entry.key.is_empty() {
            problems.push("a setting has no key".to_owned());
        } else if !keys.insert(entry.key.clone()) {
            problems.push(format!("setting '{}' is declared twice", entry.key));
        }

        if !KINDS.contains(&entry.kind.as_str()) {
            problems.push(format!(
                "setting '{}' has type '{}'; use one of {}",
                entry.key,
                entry.kind,
                KINDS.join(", ")
            ));
        }

        if entry.kind == "choice" && entry.choices.is_empty() {
            problems.push(format!("choice setting '{}' has no choices", entry.key));
        }

        problems.extend(default_problem(entry));

        for text in &entry.texts {
            if !strings.contains(text) {
                problems.push(format!(
                    "setting '{}' uses {text}, which i18n/en-US.toml does not define",
                    entry.key
                ));
            }
        }
    }

    problems
}

fn english_keys(folder: &Path) -> BTreeSet<String> {
    std::fs::read_to_string(folder.join("i18n/en-US.toml"))
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .map(|table| table.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn folder_problems(folder: &Path) -> Result<Vec<String>, String> {
    Ok(read(folder)?
        .map(|entries| problems(&entries, &english_keys(folder)))
        .unwrap_or_default())
}
