//! The theme builder's theme: read from and written as TOML, and previewed in the phone's CSS variables.

use std::collections::BTreeMap;

use astral_lint::toml_json;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::palette::{Argb, tint_of};

const DEFAULT_NAME: &str = "My Theme";
const DEFAULT_ID: &str = "my-theme";
const DEFAULT_VERSION: &str = "0.0.1";
const DEFAULT_DESCRIPTION: &str = "Made in the astral addon studio.";
const DEFAULT_SATURATION: f64 = 0.4;
const DEFAULT_NEUTRAL: f64 = 0.3;
const UNTHEMED_COLOR: &str = "#ff2bd6";
const SHOWN_EXTRA: [&str; 2] = ["tokens", "background"];

/// The phone's CSS variables, the Discord token each previews, and the surface that tints it.
const PREVIEWED: [(&str, &str, Area); 10] = [
    ("--bg", "BACKGROUND_BASE_LOWER", Area::Backgrounds),
    ("--surface", "BACKGROUND_BASE_LOW", Area::Backgrounds),
    ("--composer", "BACKGROUND_SURFACE_HIGH", Area::Backgrounds),
    ("--card", "BACKGROUND_SURFACE_HIGH", Area::Backgrounds),
    ("--text", "TEXT_DEFAULT", Area::Text),
    ("--muted", "TEXT_MUTED", Area::Text),
    ("--blurple", "BRAND_500", Area::Accents),
    ("--green", "STATUS_POSITIVE", Area::Accents),
    ("--red", "STATUS_DANGER", Area::Accents),
    ("--divider", "BORDER_SUBTLE", Area::Backgrounds),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Area {
    Backgrounds,
    Text,
    Accents,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct ColorMapping {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Surface {
    pub color: String,
    pub saturation: f64,
}

/// The surface groups a theme can tint on their own.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Surfaces {
    pub backgrounds: Surface,
    pub text: Surface,
    pub accents: Surface,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Tint {
    pub color: String,
    pub saturation: f64,
    pub neutral: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Theme {
    pub name: String,
    pub version: String,
    pub description: String,
    pub colors: Vec<ColorMapping>,
    pub gradient: Vec<String>,
    pub image: String,
    pub animation: String,
    pub opacity: f64,
    pub tint: Tint,
    pub surfaces: Surfaces,
    pub radius: f64,
    pub font: f64,
    pub elements: Vec<Map<String, Value>>,
    /// What the builder has no controls for, kept as it was written.
    pub extra: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewRequest {
    pub theme: Theme,
    /// Discord's own colours, by token.
    pub tokens: BTreeMap<String, String>,
}

/// A theme on the simulated phone.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// The CSS properties that show the theme, empty when it changes nothing.
    pub style: BTreeMap<String, String>,
    /// One loud colour for every variable the theme leaves as Discord draws it.
    pub coverage: BTreeMap<String, String>,
}

impl Surfaces {
    fn named(&self) -> [(&'static str, &Surface); 3] {
        [
            ("backgrounds", &self.backgrounds),
            ("text", &self.text),
            ("accents", &self.accents),
        ]
    }

    fn of(&self, area: Area) -> &Surface {
        match area {
            Area::Backgrounds => &self.backgrounds,
            Area::Text => &self.text,
            Area::Accents => &self.accents,
        }
    }
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn text_or(value: &Value, fallback: &str) -> String {
    value.as_str().unwrap_or(fallback).to_owned()
}

fn plain(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn surface(value: &Value) -> Surface {
    Surface {
        color: text_of(&value["color"]),
        saturation: value["saturation"].as_f64().unwrap_or_default(),
    }
}

fn element(value: &Value) -> Map<String, Value> {
    let mut rule = value.as_object().cloned().unwrap_or_default();
    let id = rule.get("id").map(plain).unwrap_or_default();
    rule.insert("id".to_owned(), Value::String(id));
    rule
}

/// What stays in the table once the fields of the builder's own controls are taken out.
fn without(table: &Map<String, Value>, known: &Value) -> Map<String, Value> {
    let mut rest = Map::new();

    for (key, value) in table {
        match (&known[key], value) {
            (Value::Null, _) => {
                rest.insert(key.clone(), value.clone());
            }
            (inside @ Value::Object(_), Value::Object(inner)) => {
                let kept = without(inner, inside);

                if !kept.is_empty() {
                    rest.insert(key.clone(), Value::Object(kept));
                }
            }
            _ => {}
        }
    }

    rest
}

fn known_fields() -> Value {
    let surface = json!({"color": true, "saturation": true});

    json!({
        "id": true,
        "name": true,
        "version": true,
        "description": true,
        "colors": true,
        "background": {"gradient": true, "image": true, "animation": true, "opacity": true},
        "tint": {
            "color": true,
            "saturation": true,
            "neutral": true,
            "backgrounds": surface,
            "text": surface,
            "accents": surface,
        },
        "radius": {"scale": true},
        "font": {"scale": true},
        "elements": true,
    })
}

/// Reads a theme's TOML, filling what it leaves out with defaults. Empty text is a theme that changes nothing.
pub fn read(text: &str) -> Result<Theme, String> {
    let table = toml_json::parse(text)?;
    let background = &table["background"];
    let tint = &table["tint"];

    Ok(Theme {
        name: text_or(&table["name"], DEFAULT_NAME),
        version: text_or(&table["version"], DEFAULT_VERSION),
        description: text_or(&table["description"], DEFAULT_DESCRIPTION),
        colors: table["colors"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(from, to)| ColorMapping {
                from: from.clone(),
                to: plain(to),
            })
            .collect(),
        gradient: items(&background["gradient"]).map(plain).collect(),
        image: text_of(&background["image"]),
        animation: text_of(&background["animation"]),
        opacity: background["opacity"].as_f64().unwrap_or(1.0),
        tint: Tint {
            color: text_of(&tint["color"]),
            saturation: tint["saturation"].as_f64().unwrap_or(DEFAULT_SATURATION),
            neutral: tint["neutral"].as_f64().unwrap_or(DEFAULT_NEUTRAL),
        },
        surfaces: Surfaces {
            backgrounds: surface(&tint["backgrounds"]),
            text: surface(&tint["text"]),
            accents: surface(&tint["accents"]),
        },
        radius: table["radius"]["scale"].as_f64().unwrap_or(1.0),
        font: table["font"]["scale"].as_f64().unwrap_or(1.0),
        elements: items(&table["elements"]).map(element).collect(),
        extra: table
            .as_object()
            .map(|table| without(table, &known_fields()))
            .unwrap_or_default(),
    })
}

fn merge(table: &mut Map<String, Value>, extra: &Map<String, Value>) {
    for (key, value) in extra {
        match (table.get_mut(key), value) {
            (Some(Value::Object(written)), Value::Object(more)) => merge(written, more),
            _ => {
                table.insert(key.clone(), value.clone());
            }
        }
    }
}

fn is_default(value: f64) -> bool {
    (value - 1.0).abs() < f64::EPSILON
}

fn slug(name: &str) -> String {
    let id = name
        .to_lowercase()
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");

    if id.is_empty() {
        DEFAULT_ID.to_owned()
    } else {
        id
    }
}

impl Theme {
    fn colour_table(&self) -> Map<String, Value> {
        self.colors
            .iter()
            .filter(|entry| Argb::parse(&entry.from).is_some() && Argb::parse(&entry.to).is_some())
            .map(|entry| (entry.from.to_uppercase(), json!(entry.to.to_uppercase())))
            .collect()
    }

    fn background_table(&self) -> Map<String, Value> {
        let mut table = Map::new();

        if !self.gradient.is_empty() {
            table.insert("gradient".to_owned(), json!(self.gradient));
        }

        for (key, address) in [("image", &self.image), ("animation", &self.animation)] {
            if !address.is_empty() {
                table.insert(key.to_owned(), json!(address));
            }
        }

        if !self.image.is_empty() || !is_default(self.opacity) {
            table.insert("opacity".to_owned(), json!(self.opacity));
        }

        table
    }

    fn tint_table(&self) -> Map<String, Value> {
        let mut table = Map::new();

        if !self.tint.color.is_empty() {
            table.insert("color".to_owned(), json!(self.tint.color));
            table.insert("saturation".to_owned(), json!(self.tint.saturation));
            table.insert("neutral".to_owned(), json!(self.tint.neutral));
        }

        for (name, surface) in self.surfaces.named() {
            if !surface.color.is_empty() {
                table.insert(name.to_owned(), json!(surface));
            }
        }

        table
    }

    /// The table astral reads, leaving out defaults and keeping what the builder has no controls for.
    fn table(&self) -> Map<String, Value> {
        let mut table = Map::new();

        for (key, value) in [
            ("id", slug(&self.name)),
            ("name", self.name.clone()),
            ("version", self.version.clone()),
            ("description", self.description.clone()),
        ] {
            table.insert(key.to_owned(), Value::String(value));
        }

        for (key, fields) in [
            ("colors", self.colour_table()),
            ("background", self.background_table()),
            ("tint", self.tint_table()),
        ] {
            if !fields.is_empty() {
                table.insert(key.to_owned(), Value::Object(fields));
            }
        }

        for (key, scale) in [("radius", self.radius), ("font", self.font)] {
            if !is_default(scale) {
                table.insert(key.to_owned(), json!({ "scale": scale }));
            }
        }

        if !self.elements.is_empty() {
            table.insert("elements".to_owned(), json!(self.elements));
        }

        merge(&mut table, &self.extra);
        table
    }

    fn changes_something(&self) -> bool {
        !self.colors.is_empty()
            || !self.gradient.is_empty()
            || !self.image.is_empty()
            || !self.animation.is_empty()
            || !self.elements.is_empty()
            || !self.tint.color.is_empty()
            || self
                .surfaces
                .named()
                .iter()
                .any(|(_, surface)| !surface.color.is_empty())
            || SHOWN_EXTRA.iter().any(|key| self.extra.contains_key(*key))
            || !is_default(self.radius)
            || !is_default(self.font)
    }

    fn tinted(&self, color: Argb, area: Area) -> Argb {
        let surface = self.surfaces.of(area);

        if let Some(own) = Argb::parse(&surface.color) {
            return tint_of(color, own, surface.saturation);
        }

        match Argb::parse(&self.tint.color) {
            Some(base) if area != Area::Accents => {
                tint_of(color, base, self.tint.saturation * self.tint.neutral)
            }
            _ => color,
        }
    }

    fn shown(&self, original: &str, area: Area) -> Option<Argb> {
        self.colors
            .iter()
            .find(|entry| entry.from.to_uppercase() == original)
            .and_then(|entry| Argb::parse(&entry.to))
            .or_else(|| Argb::parse(original).map(|color| self.tinted(color, area)))
    }

    fn background_layers(&self, base: &str) -> Vec<String> {
        let mut layers = Vec::new();

        if !self.image.is_empty() {
            let share = ((1.0 - self.opacity) * 100.0).round();
            let veil = format!("color-mix(in srgb, {base} {share}%, transparent)");

            layers.push(format!("linear-gradient({veil}, {veil})"));
            layers.push(format!(
                "center / cover no-repeat url({})",
                Value::String(self.image.clone())
            ));
        }

        let stops: Vec<String> = self
            .gradient
            .iter()
            .filter_map(|stop| Argb::parse(stop))
            .map(Argb::css)
            .collect();

        match stops.as_slice() {
            [] => {}
            [only] => layers.push(format!("linear-gradient({only}, {only})")),
            _ => layers.push(format!("linear-gradient(180deg, {})", stops.join(", "))),
        }

        layers
    }
}

pub fn write(theme: &Theme) -> String {
    toml_json::stringify(&Value::Object(theme.table()))
}

pub fn preview(PreviewRequest { theme, tokens }: &PreviewRequest) -> Preview {
    let mut style = BTreeMap::new();
    let mut coverage = BTreeMap::new();

    for (variable, token, area) in PREVIEWED {
        let original = tokens.get(token).map_or("", String::as_str);
        let shown = theme.shown(original, area).map(Argb::css);

        if shown.is_none() || shown == Argb::parse(original).map(Argb::css) {
            coverage.insert(variable.to_owned(), UNTHEMED_COLOR.to_owned());
        }

        if let Some(color) = shown {
            style.insert(variable.to_owned(), color);
        }
    }

    if !theme.changes_something() {
        style.clear();
        return Preview { style, coverage };
    }

    let base = style.get("--bg").map_or("var(--bg)", String::as_str);
    let layers = theme.background_layers(base);

    if !layers.is_empty() {
        style.insert("background".to_owned(), layers.join(", "));
    }

    style.insert("--font-scale".to_owned(), theme.font.to_string());
    style.insert("--radius-scale".to_owned(), theme.radius.to_string());

    Preview { style, coverage }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use astral_lint::toml_json;
    use serde_json::json;

    use super::{Preview, PreviewRequest, preview, read, write};

    const HANDMADE: &str = r##"
id = "midnight"
name = "Midnight"
version = "1.2.0"
description = "Late"
homepage = "https://example.com"

[[authors]]
name = "adrian"
id = "1"

[colors]
FF1A1A1E = "FF000000"

[tokens]
BACKGROUND_BASE_LOW = "#1e1b2e"

[tokens.TEXT_MUTED]
dark = "#a0a0c0"

[background]
animation = "https://example.com/stars.json"
opacity = 0.4
speed = 2

[tint.backgrounds]
color = "#101020"
saturation = 0.5
blend = "soft"

[radius]
scale = 0.5
avatars = 0.5

[[elements]]
id = "chat-input"
radius = 18
"##;

    fn shown(toml: &str) -> Preview {
        let tokens = [
            ("BACKGROUND_BASE_LOWER", "FF1A1A1E"),
            ("TEXT_DEFAULT", "FFEFEFF1"),
            ("BRAND_500", "FF5865F2"),
        ];

        preview(&PreviewRequest {
            theme: read(toml).unwrap(),
            tokens: tokens
                .map(|(name, color)| (name.to_owned(), color.to_owned()))
                .into(),
        })
    }

    #[test]
    fn a_theme_keeps_the_tables_the_builder_has_no_controls_for() {
        let written = write(&read(HANDMADE).unwrap());

        assert_eq!(toml_json::parse(&written), toml_json::parse(HANDMADE));
    }

    #[test]
    fn an_edit_changes_its_own_field_and_nothing_else() {
        let mut theme = read(HANDMADE).unwrap();
        theme.opacity = 0.8;
        theme.radius = 1.0;
        theme.surfaces.backgrounds.color.clear();
        let table = toml_json::parse(&write(&theme)).unwrap();

        assert_eq!(
            table["background"],
            json!({"animation": "https://example.com/stars.json", "opacity": 0.8, "speed": 2})
        );
        assert_eq!(table["radius"], json!({"avatars": 0.5}));
        assert_eq!(table["tint"], json!({"backgrounds": {"blend": "soft"}}));
        assert_eq!(
            table["elements"],
            json!([{"id": "chat-input", "radius": 18}])
        );
    }

    #[test]
    fn a_theme_of_only_tokens_elements_or_an_animation_has_something_to_show() {
        let has_content = |toml: &str| !shown(toml).style.is_empty();

        assert!(has_content("[tokens]\nTEXT_MUTED = \"#ffffff\""));
        assert!(has_content("[[elements]]\nid = \"a\"\nradius = 2"));
        assert!(has_content(
            "[background]\nanimation = \"https://a.b/c.json\""
        ));
        assert!(has_content("[tint.text]\ncolor = \"#ffffff\""));
        assert!(!has_content(
            "name = \"Plain\"\n[[authors]]\nname = \"a\"\nid = \"1\""
        ));
        assert!(!has_content(""));
    }

    #[test]
    fn a_preview_shows_mapped_and_tinted_colours_and_names_the_rest() {
        let Preview { style, coverage } = shown(
            "[colors]\nFF1A1A1E = \"80FF0000\"\n[tint.text]\ncolor = \"#000000\"\nsaturation = 1.0\n[background]\nimage = \"https://a.b/c.png\"\nopacity = 0.75",
        );

        assert_eq!(style["--bg"], "rgba(255, 0, 0, 0.502)");
        assert_eq!(style["--text"], "rgba(0, 0, 0, 1.000)");
        assert_eq!(style["--blurple"], "rgba(88, 101, 242, 1.000)");
        assert_eq!(
            style["background"],
            "linear-gradient(color-mix(in srgb, rgba(255, 0, 0, 0.502) 25%, transparent), color-mix(in srgb, rgba(255, 0, 0, 0.502) 25%, transparent)), center / cover no-repeat url(\"https://a.b/c.png\")"
        );
        assert!(!coverage.contains_key("--bg") && !coverage.contains_key("--text"));
        assert_eq!(coverage["--blurple"], "#ff2bd6");
        assert_ne!(coverage, BTreeMap::new());
    }
}
