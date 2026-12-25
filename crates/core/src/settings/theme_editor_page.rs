use std::sync::Arc;

use serde_json::{Value, json};

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_CHOICE, ROW_DANGER, ROW_LINK, ROW_NUMBER, ROW_SELECTED, capable, color_icon,
    format_number, host_reply, page, row, section, share_theme,
};

use crate::app::state::app;
use crate::app::theme_editor::{self, FIELDS, Field, Kind};
use crate::app::{living, own_themes, theme, theme_picture, theme_prompt};
use crate::support::host_callback::Changed;
use crate::support::translations::tr;

pub const ROUTE: &str = "theme-editor";
pub const YOURS_ROUTE: &str = "your-themes";
pub const OPEN_KEY: &str = "theme-editor";
const TEXT_LIMIT: usize = 512;
const RESET_PREFIX: &str = "reset.";
const PICK_PREFIX: &str = "pick.";
const PHOTO_KEY: &str = "photo";
const ACCENT_PREFIX: &str = "accent.";
const LIVING_PREFIX: &str = "living.";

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
fn address_detail(address: String) -> String {
    if theme_picture::local_name(&address).is_some() {
        tr("ASTRAL_THEME_PICTURE_YOURS").to_owned()
    } else {
        detail(address)
    }
}

#[optimize(size)]
fn background_rows(theme: &Value) -> Vec<Row> {
    let mut rows = rows(theme, &["background"]);
    rows.push(
        row(
            PHOTO_KEY,
            tr("ASTRAL_THEME_PICTURE_CHOOSE"),
            "res://ic_mana_image",
            ROW_ACTION,
        )
        .subtitle(tr("ASTRAL_THEME_PICTURE_NOTE")),
    );

    rows
}

#[optimize(size)]
fn living_rows(theme: &Value) -> Vec<Row> {
    let chosen = living::chosen(theme);
    let none = (living::NONE, "ASTRAL_THEME_LIVING_NONE");

    let mut rows: Vec<Row> = std::iter::once(none)
        .chain(living::SCENES.iter().map(|scene| (scene.name, scene.title)))
        .map(|(name, title)| {
            row(
                &format!("{LIVING_PREFIX}{name}"),
                tr(title),
                "res://ic_mana_image",
                if name == chosen {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            )
        })
        .collect();

    if let Some(first) = rows.first_mut() {
        first.subtitle = tr("ASTRAL_THEME_LIVING_NOTE").into();
    }

    rows
}

#[optimize(size)]
fn accent_rows(theme: &Value) -> Vec<Row> {
    let chosen = theme_editor::field("tint-color")
        .map(|field| text_of(theme, field))
        .unwrap_or_default();

    theme_picture::offered_accents(theme)
        .into_iter()
        .map(|color| {
            row(
                &format!("{ACCENT_PREFIX}{color}"),
                &color,
                &color_icon(&color),
                if color == chosen {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            )
        })
        .collect()
}

#[optimize(size)]
fn field_row(theme: &Value, field: Field) -> Row {
    match field.kind {
        Kind::Color => {
            let value = text_of(theme, field);
            row(
                &format!("text.{}", field.key),
                tr(field.title),
                &color_icon(&value),
                ROW_LINK,
            )
            .detail(detail(value))
        }
        Kind::Text => row(
            &format!("text.{}", field.key),
            tr(field.title),
            "res://ic_mana_image",
            ROW_LINK,
        )
        .detail(address_detail(text_of(theme, field))),
        Kind::Number {
            min,
            max,
            step,
            default,
        } => {
            let value = number_of(theme, field, default).clamp(min, max);
            row(
                &format!("number.{}", field.key),
                tr(field.title),
                "res://ic_mana_settings",
                ROW_NUMBER,
            )
            .detail(format_number(value))
            .stepper(
                ((max - min) / step).round() as i32,
                ((value - min) / step).round() as i32,
            )
        }
    }
}

#[optimize(size)]
fn rows(theme: &Value, sections: &[&str]) -> Vec<Row> {
    FIELDS
        .into_iter()
        .filter(|field| sections.contains(&field.section))
        .map(|field| field_row(theme, field))
        .collect()
}

#[optimize(size)]
pub fn open_row() -> Row {
    row(
        OPEN_KEY,
        tr("ASTRAL_THEME_EDITOR"),
        "res://ic_mana_paint_palette",
        ROW_LINK,
    )
}

#[optimize(size)]
fn theme_rows(theme: &Value, own: bool) -> Vec<Row> {
    let name = own_themes::text(theme, "name");
    let named = row(
        "name",
        tr("ASTRAL_THEME_NAME"),
        "res://ic_mana_pencil",
        ROW_LINK,
    )
    .detail(name);
    let mut rows = vec![
        if own {
            named
        } else {
            named.subtitle(tr("ASTRAL_THEME_COPY_NOTE"))
        },
        row(
            "duplicate",
            tr("ASTRAL_THEME_SAVE_AS_NEW"),
            "res://ic_mana_copy",
            ROW_ACTION,
        ),
        row(
            "share",
            tr("ASTRAL_THEME_SHARE"),
            "res://ic_mana_share",
            ROW_ACTION,
        ),
    ];

    if own {
        rows.push(row(
            "delete",
            tr("ASTRAL_THEME_DELETE"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ));
    }

    rows
}

#[optimize(size)]
fn own_rows(themes: &astral_sync_format::Themes, active: &str) -> Vec<Row> {
    themes
        .iter()
        .map(|(identifier, theme)| {
            row(
                &format!("{PICK_PREFIX}{identifier}"),
                own_themes::text(theme, "name"),
                "res://ic_mana_paint_palette",
                if identifier == active {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            )
        })
        .collect()
}

#[optimize(size)]
pub fn model() -> Page {
    let Some(current) = app() else {
        return page(tr("ASTRAL_THEME_EDITOR"), Vec::new());
    };

    let theme = theme_editor::starting_point(current);
    let resets: Vec<Row> = FIELDS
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
            background_rows(&theme),
        ),
    ];
    let accents = accent_rows(&theme);

    if !accents.is_empty() {
        sections.push(section(tr("ASTRAL_THEME_PICTURE_COLORS"), accents));
    }

    if !resets.is_empty() {
        sections.push(section(tr("ASTRAL_THEME_EDITOR_RESET"), resets));
    }

    sections.push(section(
        "",
        vec![row(
            YOURS_ROUTE,
            tr("ASTRAL_THEME_YOURS"),
            "res://ic_mana_paint_palette",
            ROW_LINK,
        )],
    ));
    sections.push(section(tr("ASTRAL_THEME_LIVING"), living_rows(&theme)));
    page(tr("ASTRAL_THEME_EDITOR"), sections)
}

#[optimize(size)]
pub fn yours() -> Page {
    let Some(current) = app() else {
        return page(tr("ASTRAL_THEME_YOURS"), Vec::new());
    };

    let theme = theme_editor::starting_point(current);
    let own = own_themes::all(current);
    let active = theme::active(current);

    page(
        tr("ASTRAL_THEME_YOURS"),
        vec![
            section(
                tr("ASTRAL_THEME_CURRENT"),
                theme_rows(&theme, own.contains_key(&active)),
            ),
            section(tr("ASTRAL_THEME_SAVED"), own_rows(&own, &active)),
        ],
    )
}

#[optimize(size)]
fn save(field: Field, value: Option<Value>) {
    if let Some(current) = app() {
        report(theme_editor::set(
            current,
            field,
            value,
            tr("ASTRAL_THEME_EDITOR_NAME"),
        ));
    }
}

#[optimize(size)]
fn report(saved: bool) {
    if !saved {
        crate::app::host::toast(tr("ASTRAL_THEME_SAVE_FAILED"), "");
    }
}

#[optimize(size)]
fn active_theme() -> Option<Value> {
    app().map(theme_editor::starting_point)
}

#[optimize(size)]
fn ask_name(changed: &Changed) {
    let Some(theme) = active_theme().filter(|_| capable("editText")) else {
        return;
    };

    let changed = changed.clone();
    host_reply(
        "editText",
        &json!([
            tr("ASTRAL_THEME_NAME"),
            own_themes::text(&theme, "name"),
            own_themes::MAX_NAME
        ]),
        Arc::new(move |edited: Option<String>| {
            if let (Some(edited), Some(current)) = (edited, app())
                && !own_themes::clean_name(&edited).is_empty()
            {
                report(theme_editor::rename(current, &edited));
            }

            changed();
        }),
    );
}

#[optimize(size)]
fn theme_action(key: &str, changed: &Changed) {
    let Some((current, theme)) = app().zip(active_theme()) else {
        return;
    };

    match key {
        "name" => ask_name(changed),
        "duplicate" => report(theme_editor::duplicate(
            current,
            tr("ASTRAL_THEME_EDITOR_NAME"),
        )),
        "share" => share_theme(&theme),
        "delete" => theme_prompt::ask_to_delete(
            own_themes::text(&theme, "id"),
            own_themes::text(&theme, "name"),
        ),
        _ => {}
    }
}

#[optimize(size)]
fn edit_text(field: Field, changed: &Changed) {
    if !capable("editText") {
        return;
    }

    let current = app()
        .map(|current| text_of(&theme_editor::starting_point(current), field))
        .filter(|address| theme_picture::local_name(address).is_none())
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
    if key == YOURS_ROUTE {
        return Some(YOURS_ROUTE.to_owned());
    }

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
    } else if key == PHOTO_KEY {
        if !theme_picture::choose() {
            crate::app::host::toast(tr("ASTRAL_THEME_PICTURE_FAILED"), "");
        }
    } else if let Some((field, color)) =
        theme_editor::field("tint-color").zip(key.strip_prefix(ACCENT_PREFIX))
    {
        save(field, Some(json!(color)));
    } else if let Some(name) = key.strip_prefix(LIVING_PREFIX) {
        save(living::FIELD, living::choice(name));
    } else if let Some((current, identifier)) = app().zip(key.strip_prefix(PICK_PREFIX)) {
        own_themes::apply(current, identifier);
    } else {
        theme_action(key, changed);
    }

    None
}
