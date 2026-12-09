use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::repo;

const MAX_DESCRIPTION: usize = 200;
const LOWERCASE_WORDS: [&str; 1] = ["astral"];
const PLUGIN_ID_PREFIX: &str = "astral.";
const ADDONS: [&str; 2] = ["packages", "addons"];
const CATALOG: [&str; 3] = ["packages", "catalog", "index.toml"];
const CATALOG_FIELDS: [&str; 4] = ["name", "description", "depends", "library"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AddonKind {
    Plugin,
    Internal,
    Pack,
    Theme,
}

#[derive(Deserialize)]
struct Manifest {
    id: Option<String>,
    name: Option<String>,
    description: Option<String>,
}

pub fn expected_id(kind: AddonKind, folder: &str) -> String {
    match kind {
        AddonKind::Plugin | AddonKind::Internal => format!("{PLUGIN_ID_PREFIX}{folder}"),
        AddonKind::Pack | AddonKind::Theme => folder.to_owned(),
    }
}

fn lowercase_brand(word: &str) -> bool {
    let base = word.split('\'').next().unwrap_or(word);
    LOWERCASE_WORDS.contains(&base)
}

fn title_word(word: &str) -> bool {
    lowercase_brand(word)
        || word
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
}

pub fn name_problems(kind: AddonKind, folder: &str, name: &str) -> Vec<String> {
    let mut problems = Vec::new();
    if name.trim() != name || name.contains("  ") || name.is_empty() {
        problems.push(format!(
            "name \"{name}\" needs single spaces between words and none around them"
        ));
    }
    if let Some(word) = name.split(' ').find(|word| !title_word(word)) {
        problems.push(format!(
            "name \"{name}\" is not Title Case: \"{word}\" starts lowercase"
        ));
    }
    let kebab = name.to_lowercase().replace(' ', "-");
    if kind == AddonKind::Plugin && kebab != folder {
        problems.push(format!(
            "name \"{name}\" does not match its folder {folder}; the name's words, lowercased and joined with -, are the folder"
        ));
    }
    problems
}

pub fn description_problems(description: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let first_upper = description.split(' ').next().is_some_and(|word| {
        lowercase_brand(word) || word.starts_with(|first: char| first.is_uppercase())
    });
    if !first_upper {
        problems.push("description must start with a capital letter".to_owned());
    }
    if !description.ends_with('.') {
        problems.push("description must end with a period".to_owned());
    }
    if description.trim() != description || description.contains("  ") || description.contains('\n')
    {
        problems.push("description must be one line with single spaces".to_owned());
    }
    if description.chars().count() > MAX_DESCRIPTION {
        problems.push(format!(
            "description is longer than {MAX_DESCRIPTION} characters"
        ));
    }
    problems
}

pub fn manifest_problems(kind: AddonKind, folder: &str, text: &str) -> Vec<String> {
    let manifest: Manifest = match toml::from_str(text) {
        Ok(manifest) => manifest,
        Err(error) => return vec![format!("manifest does not parse: {}", error.message())],
    };
    let mut problems = Vec::new();
    let wanted = expected_id(kind, folder);
    match manifest.id.as_deref() {
        Some(id) if id == wanted => {}
        Some(id) => problems.push(format!("id \"{id}\" should be \"{wanted}\"")),
        None => problems.push(format!("id is missing; use \"{wanted}\"")),
    }
    match manifest.name.as_deref() {
        Some(name) => problems.extend(name_problems(kind, folder, name)),
        None => problems.push("name is missing".to_owned()),
    }
    match manifest.description.as_deref() {
        Some(description) => problems.extend(description_problems(description)),
        None => problems.push("description is missing".to_owned()),
    }
    problems
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn folders(kind: &str) -> Vec<PathBuf> {
    let directory = repo::path(&[ADDONS[0], ADDONS[1], kind]);
    let mut found: Vec<PathBuf> = std::fs::read_dir(&directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

fn addons() -> Vec<(AddonKind, String, PathBuf)> {
    let mut found = Vec::new();
    for (directory, kind) in [
        ("plugins", AddonKind::Plugin),
        ("internal", AddonKind::Internal),
        ("icon-packs", AddonKind::Pack),
        ("font-packs", AddonKind::Pack),
        ("emoji-packs", AddonKind::Pack),
    ] {
        for folder in folders(directory) {
            let manifest = folder.join("manifest.toml");
            if manifest.is_file() {
                found.push((kind, stem(&folder), manifest));
            }
        }
    }
    for theme in folders("themes") {
        if theme
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            found.push((AddonKind::Theme, stem(&theme), theme));
        }
    }
    found
}

pub fn catalog_entries(text: &str) -> Result<BTreeMap<String, toml::Table>, String> {
    let catalog: toml::Table =
        toml::from_str(text).map_err(|error| format!("Failed to read the catalog: {error}"))?;
    Ok(catalog
        .into_iter()
        .filter_map(|(_, value)| value.as_array().cloned())
        .flatten()
        .filter_map(|entry| entry.as_table().cloned())
        .filter_map(|entry| Some((entry.get("id")?.as_str()?.to_owned(), entry)))
        .collect())
}

pub fn catalog_problems(
    manifest_text: &str,
    catalog: &BTreeMap<String, toml::Table>,
) -> Vec<String> {
    let Ok(manifest) = toml::from_str::<toml::Table>(manifest_text) else {
        return Vec::new();
    };
    let Some(entry) = manifest
        .get("id")
        .and_then(toml::Value::as_str)
        .and_then(|id| catalog.get(id))
    else {
        return Vec::new();
    };
    CATALOG_FIELDS
        .iter()
        .filter(|field| manifest.get(**field) != entry.get(**field))
        .map(|field| format!("{field} differs from packages/catalog/index.toml"))
        .collect()
}

pub fn check() -> Result<(), String> {
    let catalog = catalog_entries(&repo::read(&repo::path(&CATALOG))?)?;
    let mut problems = Vec::new();
    for (kind, folder, manifest) in addons() {
        let text = repo::read(&manifest)?;
        let found = manifest_problems(kind, &folder, &text)
            .into_iter()
            .chain(catalog_problems(&text, &catalog));
        for problem in found {
            problems.push(format!("{}: {problem}", repo::relative(&manifest)));
        }
    }
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!("addon manifests:\n{}", problems.join("\n")))
}
