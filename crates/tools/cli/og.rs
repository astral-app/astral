use std::path::Path;

use astral_tools_checks::site_addons::bundle_parts;
use serde_json::{Value, json};

use crate::render::{Fonts, png};
use crate::{flags::Flags, repo};

const USAGE: &str = "usage: astral og [--output target/og] [--font <ttf>]";
const WIDTH: f32 = 600.0;
const HEIGHT: f32 = 315.0;
const SCALE: f32 = 2.0;
const MAX_DESCRIPTION: usize = 150;
const BACKGROUND: u32 = 0xFF1A_1321;
const ACCENT: u32 = 0xFFA7_7BFF;
const TITLE: u32 = 0xFFF4_F0F5;
const BODY: u32 = 0xFFCC_C4D0;
const MUTED: u32 = 0xFF8E_8796;

const KINDS: [(&str, &str); 8] = [
    ("plugins", "Plugin"),
    ("themes", "Theme"),
    ("icon-packs", "Icon pack"),
    ("emoji-packs", "Emoji pack"),
    ("font-packs", "Font pack"),
    ("sound-packs", "Sound pack"),
    ("shaders", "Shader"),
    ("bundles", "Bundle"),
];

const STUDIO_DESCRIPTION: &str = "Build astral plugins, themes, icon, emoji, font and sound packs, shaders and bundles against a simulated Discord, in your browser.";

#[derive(Debug, PartialEq, Eq)]
pub struct Card {
    pub file: String,
    pub title: String,
    pub description: String,
    pub footer: String,
}

pub fn shortened(text: &str, limit: usize) -> String {
    let text = text.trim();

    if text.chars().count() <= limit {
        return text.to_owned();
    }

    let cut: String = text.chars().take(limit).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);

    format!(
        "{}\u{2026}",
        words.trim_end_matches([',', '.', ';', ':', ' '])
    )
}

fn author_names(entry: &toml::Value) -> Vec<String> {
    entry
        .get("authors")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|author| author.get("name")?.as_str().map(str::to_owned))
        .collect()
}

fn kind_label(section: &str, kind: &str, entry: &toml::Value) -> String {
    let base = entry
        .get("base")
        .and_then(toml::Value::as_str)
        .unwrap_or_default();

    let parts: Vec<String> = if section == "bundles" && !base.is_empty() {
        bundle_parts(&repo::path(&["packages", "addons", base]))
            .map(|part| part.kind.replace('-', " "))
            .collect()
    } else {
        Vec::new()
    };

    if parts.is_empty() {
        kind.to_owned()
    } else {
        format!("{kind}  \u{b7}  {}", parts.join(", "))
    }
}

fn footer(kind: &str, authors: &[String]) -> String {
    match authors {
        [] => kind.to_owned(),
        names => format!("{kind}  \u{b7}  by {}", names.join(", ")),
    }
}

pub fn catalog_cards(catalog: &toml::Table) -> Vec<Card> {
    KINDS
        .iter()
        .flat_map(|(section, kind)| {
            catalog
                .get(*section)
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(move |entry| {
                    let text = |key: &str| entry.get(key)?.as_str().map(str::to_owned);

                    Some(Card {
                        file: format!("{}.png", text("id")?),
                        title: text("name")?,
                        description: shortened(
                            &text("description").unwrap_or_default(),
                            MAX_DESCRIPTION,
                        ),
                        footer: footer(&kind_label(section, kind, entry), &author_names(entry)),
                    })
                })
        })
        .collect()
}

pub fn studio_card() -> Card {
    Card {
        file: "studio.png".to_owned(),
        title: "addon studio".to_owned(),
        description: STUDIO_DESCRIPTION.to_owned(),
        footer: "astral.llc/studio".to_owned(),
    }
}

pub fn spec(card: &Card) -> Value {
    let text = |text: &str, size: u32, color: u32, bold: bool| json!({ "type": "text", "text": text, "size": size, "color": color, "bold": bold });
    let gap = |height: u32| json!({ "type": "view", "height": height });

    json!({
        "type": "view",
        "width": WIDTH,
        "height": HEIGHT,
        "background": BACKGROUND,
        "padding": [40, 36, 40, 36],
        "children": [
            text("astral", 18, ACCENT, true),
            gap(36),
            text(&card.title, 40, TITLE, true),
            gap(12),
            text(&card.description, 20, BODY, false),
            gap(20),
            text(&card.footer, 16, MUTED, false),
        ],
    })
}

fn read_catalog() -> Result<toml::Table, String> {
    let path = repo::path(&["packages", "catalog", "index.toml"]);

    std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?
        .parse()
        .map_err(|error| format!("Failed to parse {}: {error}", path.display()))
}

fn write_card(card: &Card, output: &Path, fonts: &Fonts) -> Result<(), String> {
    let path = output.join(&card.file);
    let bytes = png("insert", &spec(card), WIDTH, SCALE, fonts, true)
        .map_err(|error| format!("Failed to render the card {}: {error}", card.file))?;

    std::fs::write(&path, bytes)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("og")
        .string("output", "target/og")
        .string("font", "")
        .parse(arguments)?;

    if !flags.rest.is_empty() {
        return Err(USAGE.into());
    }

    let output = repo::path(&[&flags.get("output")]);
    std::fs::create_dir_all(&output)
        .map_err(|error| format!("Failed to create {}: {error}", output.display()))?;

    let fonts = Fonts::load(&flags.get("font"), "")?;
    let catalog = read_catalog()?;
    let mut cards = catalog_cards(&catalog);
    cards.push(studio_card());

    for card in &cards {
        write_card(card, &output, &fonts)?;
    }

    for (section, _) in KINDS {
        let entries = catalog.get(section).and_then(toml::Value::as_array);

        for entry in entries.into_iter().flatten() {
            if let Some(identifier) = entry.get("id").and_then(toml::Value::as_str) {
                crate::og_pictures::draw(section, identifier, entry, &output)?;
            }
        }
    }

    println!("{} cards in {}", cards.len(), output.display());

    Ok(())
}
