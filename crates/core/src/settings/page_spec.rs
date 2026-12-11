//! Turns a settings page model (JSON) into the C page spec the wire page builder reads.

use core::ffi::{c_char, c_int};
use std::ffi::CString;

use serde_json::Value;

use crate::wire::pages::{
    AstralCardSpec, AstralChipSpec, AstralPageSpec, AstralRowSpec, AstralSectionSpec,
    AstralTileSpec, AstralToolButtonSpec, AstralToolbarSpec,
};

#[optimize(size)]
fn optional_text(object: &Value, key: &str) -> Option<CString> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .and_then(|text| CString::new(text).ok())
}

#[optimize(size)]
fn any_text(object: &Value, key: &str) -> Option<CString> {
    object
        .get(key)
        .and_then(Value::as_str)
        .and_then(|text| CString::new(text).ok())
}

#[optimize(size)]
fn objects(value: Option<&Value>) -> Vec<&Value> {
    match value {
        Some(object @ Value::Object(_)) => vec![object],
        Some(Value::Array(list)) => list.iter().filter(|entry| entry.is_object()).collect(),
        _ => Vec::new(),
    }
}

#[optimize(size)]
fn pointer(text: &Option<CString>) -> *const c_char {
    text.as_ref()
        .map_or(core::ptr::null(), |text| text.as_ptr())
}

#[optimize(size)]
fn integer(object: &Value, key: &str) -> i64 {
    object.get(key).and_then(Value::as_i64).unwrap_or(0)
}

#[optimize(size)]
fn boolean(object: &Value, key: &str) -> c_int {
    c_int::from(object.get(key).and_then(Value::as_bool).unwrap_or(false))
}

#[optimize(size)]
pub fn with_spec(model: &Value, body: impl FnOnce(&AstralPageSpec)) {
    if !model.is_object() {
        return;
    }

    let empty = CString::default();
    let mut texts: Vec<Option<CString>> = Vec::new();

    let mut keep = |text: Option<CString>| -> *const c_char {
        texts.push(text);
        pointer(texts.last().unwrap_or(&None))
    };

    let sections = objects(model.get("sections"));
    let mut rows: Vec<Vec<AstralRowSpec>> = Vec::new();
    let mut section_titles = Vec::new();

    for section in &sections {
        let mut section_rows = Vec::new();

        for entry in objects(section.get("rows")) {
            let key = keep(optional_text(entry, "key"));
            let title = keep(optional_text(entry, "title"));
            let button = entry.get("button").filter(|button| button.is_object());
            section_rows.push(AstralRowSpec {
                key: if key.is_null() { empty.as_ptr() } else { key },
                title: if title.is_null() {
                    empty.as_ptr()
                } else {
                    title
                },
                subtitle: keep(optional_text(entry, "subtitle")),
                detail: keep(optional_text(entry, "detail")),
                icon: keep(any_text(entry, "icon")),
                kind: integer(entry, "kind") as c_int,
                on: boolean(entry, "on"),
                steps: integer(entry, "steps") as i32,
                position: integer(entry, "position") as i32,
                button_key: keep(button.and_then(|button| optional_text(button, "key"))),
                button_title: keep(button.and_then(|button| optional_text(button, "title"))),
                button_destructive: button.map_or(0, |button| boolean(button, "destructive")),
            });
        }

        rows.push(section_rows);
        section_titles.push(keep(Some(
            CString::new(
                section
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )
            .unwrap_or_default(),
        )));
    }

    let specs: Vec<AstralSectionSpec> = rows
        .iter()
        .zip(&section_titles)
        .map(|(rows, title)| AstralSectionSpec {
            title: *title,
            rows: rows.as_ptr(),
            count: rows.len(),
        })
        .collect();
    let toolbar_model = model.get("toolbar").filter(|toolbar| toolbar.is_object());
    let chips: Vec<AstralChipSpec> =
        objects(toolbar_model.and_then(|toolbar| toolbar.get("chips")))
            .into_iter()
            .map(|chip| {
                let key = keep(optional_text(chip, "key"));
                let title = keep(optional_text(chip, "title"));

                AstralChipSpec {
                    key: if key.is_null() { empty.as_ptr() } else { key },
                    title: if title.is_null() {
                        empty.as_ptr()
                    } else {
                        title
                    },
                    selected: boolean(chip, "selected"),
                }
            })
            .collect();
    let buttons: Vec<AstralToolButtonSpec> =
        objects(toolbar_model.and_then(|toolbar| toolbar.get("buttons")))
            .into_iter()
            .map(|button| AstralToolButtonSpec {
                key: keep(optional_text(button, "key")),
                icon: keep(optional_text(button, "icon")),
            })
            .filter(|button| !button.key.is_null())
            .collect();
    let search = toolbar_model
        .and_then(|toolbar| toolbar.get("search"))
        .filter(|search| search.is_object());
    let toolbar = toolbar_model.map(|_| AstralToolbarSpec {
        chips: chips.as_ptr(),
        chip_count: chips.len(),
        buttons: buttons.as_ptr(),
        button_count: buttons.len(),
        search_key: keep(search.and_then(|search| optional_text(search, "key"))),
        search_placeholder: keep(search.and_then(|search| optional_text(search, "placeholder"))),
        search_value: keep(search.and_then(|search| any_text(search, "value"))),
    });

    let mut card_spec = |card: &Value| {
        let key = keep(optional_text(card, "key"));
        let title = keep(optional_text(card, "title"));
        let mut avatars = [core::ptr::null(); 3];
        let mut avatar_count = 0;

        for avatar in card
            .get("avatars")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if avatar_count < 3 {
                avatars[avatar_count] = keep(CString::new(avatar).ok());
                avatar_count += 1;
            }
        }

        AstralCardSpec {
            key: if key.is_null() { empty.as_ptr() } else { key },
            title: if title.is_null() {
                empty.as_ptr()
            } else {
                title
            },
            authors: keep(optional_text(card, "authors")),
            description: keep(optional_text(card, "description")),
            version: keep(optional_text(card, "version")),
            icon: keep(optional_text(card, "icon")),
            error: keep(optional_text(card, "error")),
            avatars,
            avatar_count,
            has_settings: boolean(card, "hasSettings"),
            action: keep(optional_text(card, "action")),
            action_primary: boolean(card, "actionPrimary"),
            on: boolean(card, "on"),
            failed: boolean(card, "failed"),
            locked: boolean(card, "locked"),
            group: keep(optional_text(card, "group")),
            tag: keep(optional_text(card, "tag")),
            tag_variant: match card.get("tagVariant").and_then(Value::as_str) {
                Some("brand") => 1,
                Some("new") => 2,
                _ => 0,
            },
            badge: keep(optional_text(card, "badge")),
        }
    };

    let cards: Vec<AstralCardSpec> = objects(model.get("cards"))
        .into_iter()
        .map(&mut card_spec)
        .collect();
    let header = model
        .get("header")
        .filter(|header| header.is_object())
        .map(card_spec);
    let tiles: Vec<AstralTileSpec> = objects(model.get("tiles"))
        .into_iter()
        .map(|tile| AstralTileSpec {
            key: keep(optional_text(tile, "key")),
            title: keep(any_text(tile, "title")),
            icon: keep(any_text(tile, "icon")),
        })
        .filter(|tile| !tile.key.is_null())
        .collect();
    let hero = model.get("hero").filter(|hero| hero.is_object());
    let hero_title = keep(hero.and_then(|hero| any_text(hero, "title")));
    let hero_caption = keep(hero.and_then(|hero| optional_text(hero, "caption")));
    let hero_icon = keep(hero.and_then(|hero| optional_text(hero, "icon")));
    let hero_tone = keep(hero.and_then(|hero| optional_text(hero, "tone")));
    let empty = model.get("empty").filter(|empty| empty.is_object());
    let mut empty_text = |key: &str| keep(empty.and_then(|empty| optional_text(empty, key)));
    let (empty_icon, empty_title, empty_body) =
        (empty_text("icon"), empty_text("title"), empty_text("body"));
    let (empty_button_key, empty_button_title) =
        (empty_text("buttonKey"), empty_text("buttonTitle"));
    let empty_brand = empty.map_or(0, |empty| boolean(empty, "brand"));
    let title = CString::new(
        model
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    )
    .unwrap_or_default();

    let spec = AstralPageSpec {
        title: title.as_ptr(),
        sections: specs.as_ptr(),
        count: specs.len(),
        toolbar: toolbar
            .as_ref()
            .filter(|_| {
                toolbar_model.is_some_and(|toolbar| {
                    toolbar.as_object().is_some_and(|object| !object.is_empty())
                })
            })
            .map_or(core::ptr::null(), |toolbar| {
                toolbar as *const AstralToolbarSpec
            }),
        cards: cards.as_ptr(),
        card_count: cards.len(),
        hero_title,
        hero_caption,
        hero_icon,
        hero_tone,
        tiles: tiles.as_ptr(),
        tile_count: tiles.len(),
        empty_icon,
        empty_title,
        empty_body,
        empty_button_key,
        empty_button_title,
        empty_brand,
        header: header
            .as_ref()
            .map_or(core::ptr::null(), |header| header as *const AstralCardSpec),
    };

    body(&spec);
}
