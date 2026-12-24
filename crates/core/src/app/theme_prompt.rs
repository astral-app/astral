use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::state::app;
use super::{host, own_themes};
use crate::support::translations::{tr, tr_with};

pub const PROMPT: u64 = super::recovery::PROMPT - 10;

enum Pending {
    Add(Value),
    Delete(String),
}

static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn ask(pending: Pending, spec: &Value) {
    *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(pending);
    super::confirm(PROMPT, &spec.to_string());
}

pub fn open_link(url: &str) {
    let Some(theme) = own_themes::parse_link(url) else {
        host::toast(tr("ASTRAL_THEME_LINK_INVALID"), "");
        return;
    };

    let details: Vec<Value> = own_themes::addresses(&theme)
        .into_iter()
        .map(|address| {
            json!({
                "icon": "res://ic_mana_image",
                "text": tr_with("ASTRAL_THEME_LINK_LOADS", &[("url", address)]),
            })
        })
        .collect();
    let name = own_themes::text(&theme, "name").to_owned();
    let spec = json!({
        "title": tr_with("ASTRAL_THEME_LINK_TITLE", &[("name", name)]),
        "message": tr("ASTRAL_THEME_LINK_MESSAGE"),
        "icon": "res://ic_mana_paint_palette",
        "details": details,
        "image": "",
        "confirm": tr("ASTRAL_THEME_LINK_ADD"),
        "cancel": tr("ASTRAL_LINK_CANCEL"),
        "destructive": false,
    });
    ask(Pending::Add(theme), &spec);
}

pub fn ask_to_delete(identifier: &str, name: &str) {
    let spec = json!({
        "title": tr_with("ASTRAL_THEME_DELETE_TITLE", &[("name", name.to_owned())]),
        "message": tr("ASTRAL_THEME_DELETE_MESSAGE"),
        "image": "",
        "confirm": tr("ASTRAL_THEME_DELETE"),
        "cancel": tr("ASTRAL_LINK_CANCEL"),
        "destructive": true,
    });
    ask(Pending::Delete(identifier.to_owned()), &spec);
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

pub fn answered(accepted: bool) {
    let pending = PENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();

    match pending.filter(|_| accepted) {
        Some(Pending::Add(theme)) => add(theme),
        Some(Pending::Delete(identifier)) => {
            if let Some(current) = app() {
                own_themes::delete(current, &identifier);
            }
        }
        None => {}
    }
}
