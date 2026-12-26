use crate::support::question::{Detail, Question};
use serde_json::Value;

use super::state::app;
use super::{host, own_themes};
use crate::support::translations::{tr, tr_with};

pub fn open_link(url: &str) {
    let Some(theme) = own_themes::parse_link(url) else {
        host::toast(tr("ASTRAL_THEME_LINK_INVALID"), "");
        return;
    };

    ask_to_add(theme);
}

pub fn ask_to_add(theme: Value) {
    let details: Vec<Detail> = own_themes::addresses(&theme)
        .into_iter()
        .map(|address| {
            Detail::new(
                "res://ic_mana_image",
                tr_with("ASTRAL_THEME_LINK_LOADS", &[("url", address)]),
            )
        })
        .collect();
    let name = own_themes::text(&theme, "name").to_owned();
    let question = Question {
        title: tr_with("ASTRAL_THEME_LINK_TITLE", &[("name", name)]),
        message: tr("ASTRAL_THEME_LINK_MESSAGE").into(),
        icon: "res://ic_mana_paint_palette".into(),
        details,
        confirm: tr("ASTRAL_THEME_LINK_ADD").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        ..Question::default()
    };
    super::questions::ask_to(&question, move || add(theme));
}

pub fn ask_to_delete(identifier: &str, name: &str) {
    let question = Question {
        title: tr_with("ASTRAL_THEME_DELETE_TITLE", &[("name", name.to_owned())]),
        message: tr("ASTRAL_THEME_DELETE_MESSAGE").into(),
        confirm: tr("ASTRAL_THEME_DELETE").into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive: true,
        ..Question::default()
    };
    let identifier = identifier.to_owned();
    super::questions::ask_to(&question, move || {
        if let Some(current) = app() {
            own_themes::delete(current, &identifier);
        }
    });
}

fn add(theme: Value) {
    let Some(current) = app() else { return };
    let name = own_themes::text(&theme, "name").to_owned();
    let theme = own_themes::copied(theme, &own_themes::installed(current), &name);

    if own_themes::save_and_apply(current, &theme) {
        host::toast(
            tr("ASTRAL_THEME_IMPORTED"),
            own_themes::text(&theme, "name"),
        );
    } else {
        host::toast(tr("ASTRAL_THEME_SAVE_FAILED"), "");
    }
}
