use serde_json::{Map, Value, json};

use astral_sync_format::is_own_theme;

use super::own_themes;
use super::state::App;
use super::theme;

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

pub fn starting_point(current: &App) -> Value {
    own_themes::listed(current, &theme::active(current)).unwrap_or_else(|| json!({ "colors": {} }))
}

/// The theme an edit changes: the active one when it is the user's own, otherwise a copy under a free id.
pub fn draft(active: Value, themes: &[Value], name: &str) -> Value {
    if is_own_theme(own_themes::text(&active, "id"))
        && active.get("bundled").and_then(Value::as_bool) != Some(true)
    {
        return own_themes::stripped(active);
    }

    own_themes::copied(active, themes, name)
}

pub fn value(theme: &Value, field: Field) -> Option<&Value> {
    theme.get(field.section)?.get(field.name)
}

pub fn with_value(mut theme: Value, field: Field, value: Option<Value>) -> Value {
    let Some(fields) = theme.as_object_mut() else {
        return theme;
    };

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

fn edited(current: &App, name: &str) -> Value {
    let themes = own_themes::installed(current);

    draft(starting_point(current), &themes, name)
}

pub fn set(current: &App, field: Field, value: Option<Value>, name: &str) -> bool {
    own_themes::save_and_apply(current, &with_value(edited(current, name), field, value))
}

pub fn rename(current: &App, name: &str) -> bool {
    let mut theme = edited(current, name);
    theme["name"] = json!(own_themes::clean_name(name));

    own_themes::save_and_apply(current, &theme)
}

pub fn duplicate(current: &App, name: &str) -> bool {
    let themes = own_themes::installed(current);

    own_themes::save_and_apply(
        current,
        &own_themes::copied(starting_point(current), &themes, name),
    )
}
