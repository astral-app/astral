//! Turns a settings page model into the C page spec the wire page builder reads.

use core::ffi::{c_char, c_int};
use std::ffi::CString;

use crate::settings::model::{Card, Page};

use crate::wire::pages::{
    AstralCardSpec, AstralChipSpec, AstralPageSpec, AstralPictureSpec, AstralRowSpec,
    AstralSectionSpec, AstralTileSpec, AstralToolButtonSpec, AstralToolbarSpec,
};

#[optimize(size)]
fn optional_text(text: &str) -> Option<CString> {
    (!text.is_empty())
        .then(|| CString::new(text).ok())
        .flatten()
}

#[optimize(size)]
fn any_text(text: &str) -> Option<CString> {
    CString::new(text).ok()
}

#[optimize(size)]
fn pointer(text: &Option<CString>) -> *const c_char {
    text.as_ref()
        .map_or(core::ptr::null(), |text| text.as_ptr())
}

#[optimize(size)]
const fn flag(value: bool) -> c_int {
    value as c_int
}

#[optimize(size)]
const fn tag_variant(variant: &str) -> c_int {
    match variant.as_bytes() {
        b"brand" => 1,
        b"new" => 2,
        _ => 0,
    }
}

#[optimize(size)]
pub fn with_spec(model: &Page, body: impl FnOnce(&AstralPageSpec)) {
    let empty = CString::default();
    let mut texts: Vec<Option<CString>> = Vec::new();

    let mut keep = |text: Option<CString>| -> *const c_char {
        texts.push(text);
        pointer(texts.last().unwrap_or(&None))
    };

    let mut rows: Vec<Vec<AstralRowSpec>> = Vec::new();
    let mut section_titles = Vec::new();

    for section in &model.sections {
        let mut section_rows = Vec::new();

        for entry in &section.rows {
            let key = keep(optional_text(&entry.key));
            let title = keep(optional_text(&entry.title));
            let button = entry.button.as_ref();
            section_rows.push(AstralRowSpec {
                key: if key.is_null() { empty.as_ptr() } else { key },
                title: if title.is_null() {
                    empty.as_ptr()
                } else {
                    title
                },
                subtitle: keep(optional_text(&entry.subtitle)),
                detail: keep(optional_text(&entry.detail)),
                icon: keep(any_text(&entry.icon)),
                kind: entry.kind as c_int,
                on: flag(entry.on),
                steps: entry.steps as i32,
                position: entry.position as i32,
                button_key: keep(button.and_then(|button| optional_text(&button.key))),
                button_title: keep(button.and_then(|button| optional_text(&button.title))),
                button_destructive: button.map_or(0, |button| flag(button.destructive)),
                button_picture: keep(button.and_then(|button| optional_text(&button.picture))),
            });
        }

        rows.push(section_rows);
        section_titles.push(keep(Some(
            CString::new(section.title.as_str()).unwrap_or_default(),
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
    let toolbar_model = model.toolbar.as_ref();
    let chips: Vec<AstralChipSpec> = toolbar_model
        .map(|toolbar| toolbar.chips.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|chip| {
            let key = keep(optional_text(&chip.key));
            let title = keep(optional_text(&chip.title));

            AstralChipSpec {
                key: if key.is_null() { empty.as_ptr() } else { key },
                title: if title.is_null() {
                    empty.as_ptr()
                } else {
                    title
                },
                selected: flag(chip.selected),
            }
        })
        .collect();
    let buttons: Vec<AstralToolButtonSpec> = toolbar_model
        .map(|toolbar| toolbar.buttons.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|button| AstralToolButtonSpec {
            key: keep(optional_text(&button.key)),
            icon: keep(optional_text(&button.icon)),
        })
        .filter(|button| !button.key.is_null())
        .collect();
    let search = toolbar_model.and_then(|toolbar| toolbar.search.as_ref());
    let toolbar = toolbar_model.map(|_| AstralToolbarSpec {
        chips: chips.as_ptr(),
        chip_count: chips.len(),
        buttons: buttons.as_ptr(),
        button_count: buttons.len(),
        search_key: keep(search.and_then(|search| optional_text(&search.key))),
        search_placeholder: keep(search.and_then(|search| optional_text(&search.placeholder))),
        search_value: keep(search.and_then(|search| any_text(&search.value))),
    });

    let mut card_spec = |card: &Card| {
        let key = keep(optional_text(&card.key));
        let title = keep(optional_text(&card.title));
        let mut avatars = [core::ptr::null(); 3];
        let mut avatar_count = 0;

        for avatar in card.avatars.iter().take(3) {
            avatars[avatar_count] = keep(CString::new(avatar.as_str()).ok());
            avatar_count += 1;
        }

        AstralCardSpec {
            key: if key.is_null() { empty.as_ptr() } else { key },
            title: if title.is_null() {
                empty.as_ptr()
            } else {
                title
            },
            authors: keep(optional_text(&card.authors)),
            description: keep(optional_text(&card.description)),
            version: keep(optional_text(&card.version)),
            icon: keep(optional_text(&card.icon)),
            error: keep(optional_text(&card.error)),
            avatars,
            avatar_count,
            has_settings: flag(card.has_settings),
            action: keep(optional_text(&card.action)),
            action_primary: flag(card.action_primary),
            action_picture: keep(optional_text(&card.action_picture)),
            action_key: keep(optional_text(&card.action_key)),
            preview: keep(optional_text(&card.preview)),
            menu: flag(card.menu),
            on: flag(card.on),
            failed: flag(card.failed),
            locked: flag(card.locked),
            group: keep(optional_text(&card.group)),
            tag: keep(optional_text(&card.tag)),
            tag_variant: tag_variant(&card.tag_variant),
            badge: keep(optional_text(&card.badge)),
            opens: flag(card.opens),
        }
    };

    let cards: Vec<AstralCardSpec> = model.cards.iter().map(&mut card_spec).collect();
    let header = model.header.as_ref().map(card_spec);
    let tiles: Vec<AstralTileSpec> = model
        .tiles
        .iter()
        .map(|tile| AstralTileSpec {
            key: keep(optional_text(&tile.key)),
            title: keep(any_text(&tile.title)),
            icon: keep(any_text(&tile.icon)),
        })
        .filter(|tile| !tile.key.is_null())
        .collect();
    let pictures: Vec<AstralPictureSpec> = model
        .pictures
        .iter()
        .map(|picture| AstralPictureSpec {
            key: keep(optional_text(&picture.key)),
            source: keep(optional_text(&picture.source)),
            title: keep(optional_text(&picture.title)),
            color: picture.color,
            width: picture.width,
            height: picture.height,
        })
        .collect();
    let hero = model.hero.as_ref();
    let hero_title = keep(hero.and_then(|hero| any_text(&hero.title)));
    let hero_caption = keep(hero.and_then(|hero| optional_text(&hero.caption)));
    let hero_icon = keep(hero.and_then(|hero| optional_text(&hero.icon)));
    let hero_tone = keep(hero.and_then(|hero| optional_text(&hero.tone)));
    let empty_state = model.empty.as_ref();

    let mut empty_text = |text: fn(&crate::settings::model::Empty) -> &str| {
        keep(empty_state.and_then(|state| optional_text(text(state))))
    };

    let (empty_icon, empty_title, empty_body) = (
        empty_text(|state| &state.icon),
        empty_text(|state| &state.title),
        empty_text(|state| &state.body),
    );
    let (empty_button_key, empty_button_title) = (
        empty_text(|state| &state.button_key),
        empty_text(|state| &state.button_title),
    );
    let empty_brand = empty_state.map_or(0, |state| flag(state.brand));
    let title = CString::new(model.title.as_str()).unwrap_or_default();
    let toolbar_shown = toolbar_model.is_some_and(|toolbar| {
        !toolbar.chips.is_empty() || !toolbar.buttons.is_empty() || toolbar.search.is_some()
    });

    let spec = AstralPageSpec {
        title: title.as_ptr(),
        sections: specs.as_ptr(),
        count: specs.len(),
        toolbar: toolbar
            .as_ref()
            .filter(|_| toolbar_shown)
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
        pictures: pictures.as_ptr(),
        picture_count: pictures.len(),
    };

    body(&spec);
}
