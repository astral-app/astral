use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;

const RELOAD_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    Text,
    Code,
    Heading,
}

const FAMILIES: [(&str, Family); 5] = [
    ("ggsans-", Family::Text),
    ("ggmono-", Family::Code),
    ("sourcecodepro-", Family::Code),
    ("abcgintonord-", Family::Heading),
    ("abcgintodiscordnord-", Family::Heading),
];

/// Every face a pack can bring, by its key under `[faces]`.
pub const FACES: [&str; 15] = [
    "normal",
    "medium",
    "semibold",
    "bold",
    "extrabold",
    "normal_italic",
    "medium_italic",
    "semibold_italic",
    "bold_italic",
    "extrabold_italic",
    "code",
    "code_semibold",
    "code_bold",
    "heading",
    "heading_italic",
];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Face {
    pub name: String,
    pub file: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Replacement {
    pub face: Face,
    pub weight: u16,
    pub italic: bool,
}

pub struct Loaded {
    checked: Option<Instant>,
    ready: bool,
    pack: Value,
    faces: BTreeMap<String, Face>,
}

impl Loaded {
    pub const fn nothing() -> Self {
        Loaded {
            checked: None,
            ready: false,
            pack: Value::Null,
            faces: BTreeMap::new(),
        }
    }

    /// Reads the faces again when the pack is another one, or the same one installed again.
    pub fn read(&mut self, pack: Value) -> &BTreeMap<String, Face> {
        self.checked = Some(Instant::now());
        self.ready = pack.get("ready").and_then(Value::as_bool).unwrap_or(false);

        if pack != self.pack {
            self.faces = faces_of(&pack);
            self.pack = pack;
        }

        &self.faces
    }
}

static LOADED: Mutex<Loaded> = Mutex::new(Loaded::nothing());

pub fn weight_of(style: &str) -> (&'static str, u16) {
    match style.trim_end_matches("Italic") {
        "Black" => ("black", 900),
        "ExtraBold" => ("extrabold", 800),
        "Bold" => ("bold", 700),
        "Semibold" => ("semibold", 600),
        "Medium" => ("medium", 500),
        _ => ("normal", 400),
    }
}

/// The family and style of one of Discord's fonts, from its iOS name or its Android asset path.
pub fn requested_font(requested: &str) -> Option<(Family, &str)> {
    let name = requested.rsplit('/').next().unwrap_or(requested);
    let name = name.split_once('.').map_or(name, |(stem, _)| stem);

    FAMILIES.iter().find_map(|(prefix, family)| {
        name.get(..prefix.len())
            .filter(|start| start.eq_ignore_ascii_case(prefix))
            .map(|_| (*family, &name[prefix.len()..]))
    })
}

/// The faces that can stand in for a style, the closest first. Text faces never replace code or headings.
fn candidates(family: Family, weight: &str, italic: bool) -> Vec<String> {
    match (family, italic) {
        (Family::Text, true) => vec![
            format!("{weight}_italic"),
            weight.to_owned(),
            "normal_italic".to_owned(),
            "normal".to_owned(),
        ],
        (Family::Text, false) => vec![weight.to_owned(), "normal".to_owned()],
        (Family::Code, _) => vec![format!("code_{weight}"), "code".to_owned()],
        (Family::Heading, true) => vec!["heading_italic".to_owned(), "heading".to_owned()],
        (Family::Heading, false) => vec!["heading".to_owned()],
    }
}

#[cfg(feature = "graphics")]
fn postscript_name(file: &str) -> Option<String> {
    let data = std::fs::read(file).ok()?;

    astral_graphics::typeface::Typeface::parse(&data)?.postscript_name()
}

#[cfg(not(feature = "graphics"))]
fn postscript_name(_: &str) -> Option<String> {
    None
}

pub fn faces_of(spec: &Value) -> BTreeMap<String, Face> {
    let Some(listed) = spec.get("faces").and_then(Value::as_object) else {
        return BTreeMap::new();
    };

    listed
        .iter()
        .filter_map(|(weight, face)| {
            let file = face
                .get("file")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();

            let name = if file.is_empty() {
                face.get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            } else {
                postscript_name(&file).unwrap_or_default()
            };

            (!name.is_empty() || !file.is_empty()).then(|| (weight.clone(), Face { name, file }))
        })
        .collect()
}

fn current_faces(spec: impl FnOnce() -> String) -> BTreeMap<String, Face> {
    let mut loaded = LOADED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let fresh = loaded.ready
        && loaded
            .checked
            .is_some_and(|checked| checked.elapsed() < RELOAD_INTERVAL);

    if fresh {
        return loaded.faces.clone();
    }

    loaded
        .read(serde_json::from_str(&spec()).unwrap_or(Value::Null))
        .clone()
}

pub fn pick(faces: &BTreeMap<String, Face>, requested: &str) -> Option<Replacement> {
    let (family, style) = requested_font(requested)?;
    let (weight, value) = weight_of(style);
    let italic = style.ends_with("Italic");
    let face = candidates(family, weight, italic)
        .iter()
        .find_map(|name| faces.get(name))?
        .clone();

    Some(Replacement {
        face,
        weight: value,
        italic,
    })
}

pub fn replacement(requested: &str) -> Option<Replacement> {
    requested_font(requested)?;

    pick(&current_faces(super::font_faces), requested)
}
