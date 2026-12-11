use serde_json::{Map, Value, json};

use super::state::App;
use super::theme;

pub const CUSTOM_THEME: &str = "custom";
const CUSTOM_VERSION: &str = "0.0.1";
const LISTING_ONLY: [&str; 3] = ["path", "bundled", "description"];

#[derive(Clone, Copy)]
pub enum Kind {
    Color,
    Text,
    Number {
        min: f64,
        max: f64,
        step: f64,
        default: f64,
    },
}

#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub section: &'static str,
    pub name: &'static str,
    pub title: &'static str,
    pub kind: Kind,
}

pub const FIELDS: [Field; 7] = [
    Field {
        key: "tint-color",
        section: "tint",
        name: "color",
        title: "ASTRAL_THEME_EDITOR_ACCENT",
        kind: Kind::Color,
    },
    Field {
        key: "tint-saturation",
        section: "tint",
        name: "saturation",
        title: "ASTRAL_THEME_EDITOR_SATURATION",
        kind: Kind::Number {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 0.0,
        },
    },
    Field {
        key: "radius-scale",
        section: "radius",
        name: "scale",
        title: "ASTRAL_THEME_EDITOR_RADIUS",
        kind: Kind::Number {
            min: 0.0,
            max: 2.0,
            step: 0.1,
            default: 1.0,
        },
    },
    Field {
        key: "font-scale",
        section: "font",
        name: "scale",
        title: "ASTRAL_THEME_EDITOR_FONT",
        kind: Kind::Number {
            min: 0.8,
            max: 1.3,
            step: 0.02,
            default: 1.0,
        },
    },
    Field {
        key: "background-image",
        section: "background",
        name: "image",
        title: "ASTRAL_THEME_EDITOR_IMAGE",
        kind: Kind::Text,
    },
    Field {
        key: "background-animation",
        section: "background",
        name: "animation",
        title: "ASTRAL_THEME_EDITOR_ANIMATION",
        kind: Kind::Text,
    },
    Field {
        key: "background-opacity",
        section: "background",
        name: "opacity",
        title: "ASTRAL_THEME_EDITOR_OPACITY",
        kind: Kind::Number {
            min: 0.0,
            max: 1.0,
            step: 0.05,
            default: 1.0,
        },
    },
];

pub fn field(key: &str) -> Option<Field> {
    FIELDS.into_iter().find(|field| field.key == key)
}

fn listed(current: &App, identifier: &str) -> Option<Value> {
    theme::list(current)
        .as_array()?
        .iter()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(identifier))
        .cloned()
}

pub fn starting_point(current: &App) -> Value {
    listed(current, CUSTOM_THEME)
        .or_else(|| listed(current, &theme::active(current)))
        .unwrap_or_else(|| json!({ "colors": {} }))
}

pub fn value(theme: &Value, field: Field) -> Option<&Value> {
    theme.get(field.section)?.get(field.name)
}

pub fn with_value(mut theme: Value, field: Field, value: Option<Value>, name: &str) -> Value {
    let Some(fields) = theme.as_object_mut() else {
        return theme;
    };

    for key in LISTING_ONLY {
        fields.remove(key);
    }

    fields.insert("id".into(), json!(CUSTOM_THEME));
    fields.insert("name".into(), json!(name));
    fields.insert("version".into(), json!(CUSTOM_VERSION));
    fields
        .entry("colors")
        .or_insert_with(|| Value::Object(Map::new()));
    let section = fields
        .entry(field.section)
        .or_insert_with(|| Value::Object(Map::new()));

    if let Some(section) = section.as_object_mut() {
        match value {
            Some(value) => section.insert(field.name.into(), value),
            None => section.remove(field.name),
        };
    }

    if fields
        .get(field.section)
        .and_then(Value::as_object)
        .is_some_and(Map::is_empty)
    {
        fields.remove(field.section);
    }

    theme
}

pub fn to_toml(theme: &Value) -> Option<String> {
    toml::to_string(theme).ok()
}

fn write(current: &App, contents: &str) -> bool {
    let directory = std::path::Path::new(&current.state).join("themes");
    let target = directory.join(format!("{CUSTOM_THEME}.toml"));
    let staging = directory.join(format!(".{CUSTOM_THEME}.toml.partial"));
    std::fs::create_dir_all(&directory).is_ok()
        && std::fs::write(&staging, contents).is_ok()
        && std::fs::rename(&staging, &target).is_ok()
}

pub fn set(current: &App, field: Field, value: Option<Value>, name: &str) -> bool {
    let theme = with_value(starting_point(current), field, value, name);

    let Some(contents) = to_toml(&theme) else {
        return false;
    };

    if !write(current, &contents) {
        return false;
    }

    theme::apply(current, CUSTOM_THEME);
    super::refresh_settings();
    true
}
