use serde_json::{Value, json};

use super::{
    ROW_ACTION, ROW_CHOICE, ROW_LINK, ROW_SELECTED, ROW_SWITCH, page, row, section, store_setting,
};

use crate::app::toast_style::{self, ADDON_CHOOSES};
use crate::app::toasts;
use crate::settings::model::{Page, Row, Section};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "messages";
const PREVIEW: &str = "preview";
const PREVIEW_TOAST: u64 = 0;
const CHOICE: &str = "choice.";
const SWITCH: &str = "switch.";
const MILLISECONDS: u64 = 1000;

#[optimize(size)]
pub(super) fn link_row() -> Row {
    row(ROUTE, tr("ASTRAL_MESSAGES"), "res://ic_mana_chat", ROW_LINK)
        .subtitle(tr("ASTRAL_MESSAGES_SUBTITLE"))
}

#[optimize(size)]
fn position_title(position: &str) -> String {
    tr(match position {
        ADDON_CHOOSES => "ASTRAL_MESSAGES_POSITION_ADDON",
        "bottom" => "ASTRAL_MESSAGES_POSITION_BOTTOM",
        _ => "ASTRAL_MESSAGES_POSITION_TOP",
    })
    .to_owned()
}

#[optimize(size)]
fn duration_title(milliseconds: &str) -> String {
    let seconds = milliseconds.parse::<u64>().unwrap_or_default() / MILLISECONDS;

    tr_with("ASTRAL_MESSAGES_SECONDS", &[("count", seconds.to_string())])
}

#[optimize(size)]
fn choices(
    title: &'static str,
    setting: &str,
    options: &[&str],
    chosen: &str,
    label: fn(&str) -> String,
) -> Section {
    let rows = options
        .iter()
        .map(|option| {
            let kind = if *option == chosen {
                ROW_SELECTED
            } else {
                ROW_CHOICE
            };

            row(
                &format!("{CHOICE}{setting}.{option}"),
                &label(option),
                "",
                kind,
            )
        })
        .collect();

    section(tr(title), rows)
}

#[optimize(size)]
pub(super) fn model() -> Page {
    let look = section(
        "",
        vec![
            row(
                PREVIEW,
                tr("ASTRAL_MESSAGES_PREVIEW"),
                "res://ic_mana_eye",
                ROW_ACTION,
            ),
            row(
                toast_style::FOLLOWS_THEME,
                tr("ASTRAL_MESSAGES_FOLLOW_THEME"),
                "res://ic_mana_paint_palette",
                ROW_SWITCH,
            )
            .subtitle(tr("ASTRAL_MESSAGES_FOLLOW_THEME_SUBTITLE"))
            .on(toast_style::follows_theme()),
        ],
    );

    page(
        tr("ASTRAL_MESSAGES"),
        vec![
            look,
            choices(
                "ASTRAL_MESSAGES_POSITION",
                toast_style::POSITION,
                &toast_style::POSITIONS,
                toast_style::position(),
                position_title,
            ),
            choices(
                "ASTRAL_MESSAGES_DURATION",
                toast_style::DURATION,
                &toast_style::DURATIONS,
                toast_style::duration_choice(),
                duration_title,
            ),
            choices(
                "ASTRAL_MESSAGES_LIMIT",
                toast_style::LIMIT,
                &toast_style::LIMITS,
                toast_style::limit_choice(),
                str::to_owned,
            ),
        ],
    )
}

fn preview() -> Value {
    json!({
        "title": tr("ASTRAL_MESSAGES_PREVIEW_TITLE"),
        "content": tr("ASTRAL_MESSAGES_PREVIEW_CONTENT"),
        "icon": "res://ic_mana_circle_check",
        "preview": true,
    })
}

#[optimize(size)]
pub(super) fn action(key: &str) {
    if let Some(setting) = key.strip_prefix(SWITCH) {
        if setting == toast_style::FOLLOWS_THEME {
            store_setting(setting, json!(!toast_style::follows_theme()));
        }
    } else if let Some((setting, chosen)) = key
        .strip_prefix(CHOICE)
        .and_then(|choice| choice.rsplit_once('.'))
    {
        store_setting(setting, json!(chosen));
    } else if key != PREVIEW {
        return;
    }

    toasts::show(PREVIEW_TOAST, &preview());
}
