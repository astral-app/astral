use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::settings::model;
use crate::support::translations::tr;

const SOURCE: &str = include_str!("pages.toml");
const TRANSLATED_PREFIX: &str = "ASTRAL_";
const PROVIDED_PREFIX: char = '@';
const ICON_PREFIX: &str = "ic_";

#[derive(Deserialize)]
pub struct Page {
    pub title: String,
    #[serde(default)]
    pub hero: Option<Hero>,
    #[serde(default)]
    pub tiles: Vec<Tile>,
    #[serde(default)]
    pub sections: Vec<Section>,
}

/// The centred block at the top of a page: astral's logo, or `icon` in a circle, over an optional title and a muted
/// caption.
#[derive(Deserialize)]
pub struct Hero {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub icon: String,
    /// How the icon's circle is coloured: `brand`, `positive`, `warning`, `critical` or `neutral`.
    #[serde(default)]
    pub tone: String,
}

/// One quick-action tile: an icon over a short label, pressed like a link row.
#[derive(Deserialize)]
pub struct Tile {
    pub key: String,
    pub title: String,
    pub icon: String,
}

#[derive(Deserialize)]
pub struct Section {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub insert: String,
    #[serde(default)]
    pub rows: Vec<Row>,
}

#[derive(Deserialize)]
pub struct Row {
    #[serde(default)]
    pub insert: String,
    #[serde(default)]
    pub when: String,
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub on: String,
}

pub trait Source {
    fn value(&self, name: &str) -> Value;
    fn rows(&self, name: &str) -> Vec<model::Row>;
    fn section(&self, name: &str) -> Option<model::Section>;
    fn setting(&self, key: &str) -> bool;
}

#[optimize(size)]
pub fn pages() -> &'static HashMap<String, Page> {
    static PAGES: OnceLock<HashMap<String, Page>> = OnceLock::new();

    PAGES.get_or_init(|| {
        toml::from_str(SOURCE).unwrap_or_else(|error| panic!("settings/pages.toml: {error}"))
    })
}

#[optimize(size)]
pub fn kind_number(kind: &str) -> Option<i64> {
    match kind {
        "link" => Some(0),
        "switch" => Some(1),
        "info" => Some(2),
        "selected" => Some(4),
        "choice" => Some(5),
        "number" => Some(6),
        "action" => Some(7),
        _ => None,
    }
}

#[optimize(size)]
fn text(source: &dyn Source, raw: &'static str) -> Value {
    if let Some(name) = raw.strip_prefix(PROVIDED_PREFIX) {
        return source.value(name);
    }

    if raw.starts_with(TRANSLATED_PREFIX) {
        return json!(tr(raw));
    }

    json!(raw)
}

#[optimize(size)]
fn icon(raw: &str) -> String {
    if raw.starts_with(ICON_PREFIX) {
        format!("res://{raw}")
    } else {
        raw.to_owned()
    }
}

#[optimize(size)]
fn text_string(source: &dyn Source, raw: &'static str) -> String {
    match text(source, raw) {
        Value::String(text) => text,
        _ => String::new(),
    }
}

#[optimize(size)]
fn declared_row(source: &dyn Source, row: &'static Row) -> model::Row {
    let kind = kind_number(&row.kind).unwrap_or(0);
    let built = model::Row::new(
        &row.key,
        &text_string(source, &row.title),
        &icon(&row.icon),
        kind,
    )
    .subtitle(text_string(source, &row.subtitle))
    .detail(text_string(source, &row.detail));

    if row.kind != "switch" {
        return built;
    }

    let on = if row.on.is_empty() {
        source.setting(&row.key)
    } else {
        text(source, &row.on).as_bool().unwrap_or(false)
    };

    built.on(on)
}

#[optimize(size)]
fn rows(source: &dyn Source, declared: &'static [Row]) -> Vec<model::Row> {
    declared
        .iter()
        .filter(|row| row.when.is_empty() || source.setting(&row.when))
        .flat_map(|row| {
            if row.insert.is_empty() {
                vec![declared_row(source, row)]
            } else {
                source.rows(&row.insert)
            }
        })
        .collect()
}

#[optimize(size)]
fn hero(source: &dyn Source, hero: &'static Hero) -> model::Hero {
    let raw_icon = text_string(source, &hero.icon);

    model::Hero {
        title: text_string(source, &hero.title),
        caption: text_string(source, &hero.caption),
        icon: if raw_icon.is_empty() {
            raw_icon
        } else {
            icon(&raw_icon)
        },
        tone: text_string(source, &hero.tone),
    }
}

#[optimize(size)]
pub fn render(route: &str, source: &dyn Source) -> Option<model::Page> {
    let page = pages().get(route)?;
    let tiles = page
        .tiles
        .iter()
        .map(|tile| model::Tile {
            key: tile.key.clone(),
            title: text_string(source, &tile.title),
            icon: icon(&tile.icon),
        })
        .collect();
    let sections = page
        .sections
        .iter()
        .filter_map(|section| {
            if !section.insert.is_empty() {
                return source.section(&section.insert);
            }

            Some(model::Section::new(
                &text_string(source, &section.title),
                rows(source, &section.rows),
            ))
        })
        .collect();

    Some(model::Page {
        hero: page.hero.as_ref().map(|declared| hero(source, declared)),
        tiles,
        ..model::Page::new(&text_string(source, &page.title), sections)
    })
}
