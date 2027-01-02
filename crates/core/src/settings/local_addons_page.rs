use std::sync::Arc;

use serde_json::json;

use super::model::{Page, Row};
use super::pages::{
    ROW_ACTION, ROW_INFO, ROW_LINK, ROW_SWITCH, capable, host_reply, page, row, section,
};
use crate::app::host;
use crate::app::local_addon_words;
use crate::app::local_addons::{self, LocalAddon, MAX_WISH};
use crate::app::state::app;
use crate::app::tweak_words;
use crate::support::host_callback::Changed;
use crate::support::translations::tr;

pub const ROUTE: &str = "local-addons";
pub const ONE_ROUTE: &str = "local-addons-one:";
const DESCRIBE: &str = "describe";
const REMOVE: &str = "remove";
const ON: &str = "on";
const SWITCH: &str = "switch.";

fn find(id: &str) -> Option<LocalAddon> {
    app().and_then(|current| local_addons::find(current, id))
}

pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_LOCAL_ADDONS"),
        "res://ic_mana_magic_wand",
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_LOCAL_ADDONS_SUBTITLE"))
}

fn describe_row() -> Row {
    if !tweak_words::available() {
        return row(
            "needs-model",
            tr("ASTRAL_LOCAL_ADDON_NEEDS_MODEL"),
            "res://ic_mana_circle_information",
            ROW_INFO,
        );
    }

    row(
        DESCRIBE,
        tr("ASTRAL_LOCAL_ADDON_DESCRIBE"),
        "res://ic_mana_sparkles",
        ROW_ACTION,
    )
    .subtitle(tr("ASTRAL_LOCAL_ADDON_DESCRIBE_SUBTITLE"))
}

pub fn model() -> Page {
    let made = app().map(local_addons::all).unwrap_or_default();
    let mut sections = vec![section("", vec![describe_row()])];

    if !made.is_empty() {
        let rows = made
            .iter()
            .map(|addon| {
                row(
                    &format!("{ONE_ROUTE}{}", addon.id),
                    &addon.wish,
                    "res://ic_mana_magic_wand",
                    ROW_LINK,
                )
                .subtitle(addon.summary())
            })
            .collect();
        sections.push(section(tr("ASTRAL_LOCAL_ADDONS_SYNC"), rows));
    }

    page(tr("ASTRAL_LOCAL_ADDONS"), sections)
}

pub fn one(id: &str) -> Page {
    let Some(addon) = find(id) else {
        return page(tr("ASTRAL_LOCAL_ADDONS"), Vec::new());
    };
    let steps = addon
        .explained()
        .into_iter()
        .enumerate()
        .map(|(place, detail)| {
            row(
                &format!("step.{place}"),
                &detail.text,
                &detail.icon,
                ROW_INFO,
            )
        })
        .collect();
    let mut last = Vec::new();

    if tweak_words::available() {
        last.push(row(
            DESCRIBE,
            tr("ASTRAL_LOCAL_ADDON_DESCRIBE_AGAIN"),
            "res://ic_mana_pencil",
            ROW_ACTION,
        ));
    }

    last.push(row(
        REMOVE,
        tr("ASTRAL_REMOVE"),
        "res://ic_mana_trash",
        ROW_ACTION,
    ));

    page(
        tr("ASTRAL_LOCAL_ADDONS"),
        vec![
            section(
                "",
                vec![row(ON, &addon.wish, "res://ic_mana_magic_wand", ROW_SWITCH).on(addon.on)],
            ),
            section(tr("ASTRAL_LOCAL_ADDON_DOES"), steps),
            section("", last),
        ],
    )
}

fn ask_for_wish(before: &str, id: &str, changed: Changed) {
    let replaces = id.to_owned();

    host_reply(
        "editText",
        &json!([tr("ASTRAL_LOCAL_ADDON_DESCRIBE"), before, MAX_WISH]),
        Arc::new(move |wish: Option<String>| {
            let Some(wish) = wish.filter(|wish| !wish.trim().is_empty()) else {
                return;
            };

            if !local_addon_words::make(&wish, &replaces, changed.clone()) {
                host::toast(tr("ASTRAL_LOCAL_ADDON_NO_MODEL"), "");
            }
        }),
    );
}

fn describe(before: String, id: String, changed: Changed) {
    if !capable("editText") || !tweak_words::available() {
        return;
    }

    if tweak_words::allowed() {
        ask_for_wish(&before, &id, changed);
    } else {
        tweak_words::ask_permission(move || ask_for_wish(&before, &id, changed));
    }
}

pub fn action(route: &str, key: &str, changed: &Changed) -> Option<String> {
    if key.starts_with(ONE_ROUTE) {
        return Some(key.to_owned());
    }

    let id = route.strip_prefix(ONE_ROUTE).unwrap_or_default();
    let addon = find(id);

    if key == DESCRIBE {
        let before = addon.map(|addon| addon.wish).unwrap_or_default();
        describe(before, id.to_owned(), changed.clone());
    } else if let (Some(current), Some(addon)) = (app(), addon) {
        if key == REMOVE {
            local_addons::remove(current, id);
            super::navigator::back();
        } else if key.strip_prefix(SWITCH) == Some(ON) {
            let on = !addon.on;
            local_addons::save(current, LocalAddon { on, ..addon });
        }
    }

    None
}
