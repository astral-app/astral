use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::sdk::Sdk;

const CATALOG: &str = include_str!("../../../../packages/sdk/flow.toml");
pub(crate) const LIBRARY: &str = include_str!("../../../../packages/sdk/library/astral.lua");

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StepWords {
    pub title: Option<String>,
    pub value: Option<String>,
    pub trigger: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Words {
    #[serde(default)]
    categories: BTreeMap<String, String>,
    #[serde(default)]
    steps: BTreeMap<String, StepWords>,
}

pub struct Vocabulary {
    pub sdk: Sdk,
    pub words: Words,
}

pub fn vocabulary() -> &'static Vocabulary {
    static VOCABULARY: OnceLock<Vocabulary> = OnceLock::new();
    VOCABULARY.get_or_init(|| Vocabulary {
        sdk: Sdk::parse(LIBRARY),
        words: toml::from_str(CATALOG).unwrap_or_default(),
    })
}

impl Words {
    pub fn step(&self, path: &str) -> Option<&StepWords> {
        self.steps.get(path)
    }

    pub fn title(&self, path: &str) -> String {
        self.step(path)
            .and_then(|words| words.title.clone())
            .unwrap_or_else(|| sentence(&humanize(last_segment(path))))
    }

    pub fn value(&self, path: &str) -> Option<String> {
        self.step(path).and_then(|words| words.value.clone())
    }

    pub fn trigger(&self, path: &str) -> Option<String> {
        self.step(path).and_then(|words| words.trigger.clone())
    }

    pub fn category(&self, path: &str) -> String {
        let namespace = path
            .strip_prefix("astral.")
            .and_then(|rest| rest.split(['.', ':']).next())
            .unwrap_or_default();

        if let Some(category) = self.categories.get(namespace) {
            return category.clone();
        }

        match namespace {
            "Section" => "Settings".into(),
            "Pill" | "Color" => "Screen".into(),
            _ if path.starts_with("astral.") => "More".into(),
            _ => "Lua".into(),
        }
    }
}

pub fn last_segment(path: &str) -> &str {
    path.rsplit(['.', ':']).next().unwrap_or(path)
}

pub fn humanize(name: &str) -> String {
    let mut words = String::new();
    let mut previous_lower = false;

    for character in name.chars() {
        if character == '_' {
            words.push(' ');
            previous_lower = false;
            continue;
        }

        if character.is_uppercase() && previous_lower {
            words.push(' ');
        }

        previous_lower = character.is_lowercase() || character.is_ascii_digit();
        words.extend(character.to_lowercase());
    }

    let trimmed = words.trim();
    let trimmed = trimmed.strip_suffix(" ms").map_or_else(
        || trimmed.to_owned(),
        |rest| format!("{rest} (milliseconds)"),
    );

    if trimmed == "id" {
        return "ID".into();
    }

    trimmed.replace(" id", " ID")
}

pub fn sentence(text: &str) -> String {
    let mut characters = text.chars();

    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}
