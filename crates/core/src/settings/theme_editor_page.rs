use std::sync::Arc;

use serde_json::{Value, json};

use super::pages::{
    ROW_ACTION, ROW_LINK, ROW_NUMBER, capable, color_icon, format_number, host_reply, page, row,
    section, with,
};

use crate::app::state::app;
use crate::app::theme_editor::{self, FIELDS, Field, Kind};
use crate::support::host_callback::Changed;
use crate::support::translations::tr;

pub const ROUTE: &str = "theme-editor";
pub const OPEN_KEY: &str = "theme-editor";
const TEXT_LIMIT: usize = 512;
const RESET_PREFIX: &str = "reset.";

#[optimize(size)]
fn text_of(theme: &Value, field: Field) -> String {
    theme_editor::value(theme, field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[optimize(size)]
fn number_of(theme: &Value, field: Field, default: f64) -> f64 {
    theme_editor::value(theme, field)
        .and_then(Value::as_f64)
        .unwrap_or(default)
}

#[optimize(size)]
fn detail(text: String) -> String {
    if text.is_empty() {
        tr("ASTRAL_AUTOMATIC").to_owned()
    } else {
        text
    }
}

#[optimize(size)]
fn field_row(theme: &Value, field: Field) -> Value {
    match field.kind {
        Kind::Color => {
            let value = text_of(theme, field);
            with(
                row(
                    &format!("text.{}", field.key),
                    tr(field.title),
                    &color_icon(&value),
                    ROW_LINK,
                ),
                json!({ "detail": detail(value) }),
            )
        }
        Kind::Text => with(
            row(
                &format!("text.{}", field.key),
                tr(field.title),
                "res://ic_mana_image",
                ROW_LINK,
            ),
            json!({ "detail": detail(text_of(theme, field)) }),
        ),
        Kind::Number {
            min,
            max,
            step,
            default,
        } => {
            let value = number_of(theme, field, default).clamp(min, max);
            with(
                row(
                    &format!("number.{}", field.key),
                    tr(field.title),
                    "res://ic_mana_settings",
                    ROW_NUMBER,
                ),
                json!({
                    "detail": format_number(value),
                    "steps": ((max - min) / step).round() as i32,
                    "position": ((value - min) / step).round() as i32,
                }),
            )
        }
    }
}

#[optimize(size)]
fn rows(theme: &Value, sections: &[&str]) -> Vec<Value> {
    FIELDS
        .into_iter()
        .filter(|field| sections.contains(&field.section))
        .map(|field| field_row(theme, field))
        .collect()
}

#[optimize(size)]
pub fn open_row() -> Value {
    row(
        OPEN_KEY,
        tr("ASTRAL_THEME_EDITOR"),
        "res://ic_mana_paint_palette",
        ROW_LINK,
    )
}

#[optimize(size)]
pub fn model() -> Value {
    let Some(current) = app() else {
        return page(tr("ASTRAL_THEME_EDITOR"), Vec::new());
    };

    let theme = theme_editor::starting_point(current);
    let resets: Vec<Value> = FIELDS
        .into_iter()
        .filter(|field| theme_editor::value(&theme, *field).is_some())
        .map(|field| {
            row(
                &format!("{RESET_PREFIX}{}", field.key),
                tr(field.title),
                "res://ic_mana_trash",
                ROW_ACTION,
            )
        })
        .collect();
    let mut sections = vec![
        section(tr("ASTRAL_THEME_EDITOR_COLORS"), rows(&theme, &["tint"])),
        section(
            tr("ASTRAL_THEME_EDITOR_SHAPE"),
            rows(&theme, &["radius", "font"]),
        ),
        section(
            tr("ASTRAL_THEME_EDITOR_BACKGROUND"),
            rows(&theme, &["background"]),
        ),
    ];

    if !resets.is_empty() {
        sections.push(section(tr("ASTRAL_THEME_EDITOR_RESET"), resets));
    }

    page(tr("ASTRAL_THEME_EDITOR"), sections)
}

#[optimize(size)]
fn save(field: Field, value: Option<Value>) {
    if let Some(current) = app() {
        theme_editor::set(current, field, value, tr("ASTRAL_THEME_EDITOR_NAME"));
    }
}

#[optimize(size)]
fn edit_text(field: Field, changed: &Changed) {
    if !capable("editText") {
        return;
    }

    let current = app()
        .map(|current| text_of(&theme_editor::starting_point(current), field))
        .unwrap_or_default();
    let changed = changed.clone();
    host_reply(
        "editText",
        &json!([tr(field.title), current, TEXT_LIMIT]),
        Arc::new(move |edited: Option<String>| {
            if let Some(edited) = edited {
                let trimmed = edited.trim();
                save(field, (!trimmed.is_empty()).then(|| json!(trimmed)));
            }

            changed();
        }),
    );
}

#[optimize(size)]
fn set_position(field: Field, position: &str) {
    let Kind::Number { min, max, step, .. } = field.kind else {
        return;
    };

    let Ok(position) = position.trim().parse::<f64>() else {
        return;
    };

    let value = ((min + position.round() * step) * 1000.0).round() / 1000.0;
    save(field, Some(json!(value.clamp(min, max))));
}

#[optimize(size)]
pub fn action(key: &str, changed: &Changed) -> Option<String> {
    if let Some(field) = key.strip_prefix("text.").and_then(theme_editor::field) {
        edit_text(field, changed);
    } else if let Some((name, position)) = key
        .strip_prefix("number.")
        .and_then(|rest| rest.rsplit_once('='))
        && let Some(field) = theme_editor::field(name)
    {
        set_position(field, position);
    } else if let Some(field) = key.strip_prefix(RESET_PREFIX).and_then(theme_editor::field) {
        save(field, None);
    }

    None
}
