use std::sync::Arc;

use serde_json::json;

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_INFO, ROW_LINK, ROW_SWITCH, capable, host_reply, page, row, section,
};

use crate::app::host::{self, Request};
use crate::app::state::app;
use crate::app::tweak_words::{self, MAX_WORDS};
use crate::app::tweaks::{self, ELEMENTS, SHARED_PREFIX, Tweak};
use crate::support::host_callback::Changed;
use crate::support::translations::tr;

pub const ROUTE: &str = "tweaks";
pub const PARTS_ROUTE: &str = "tweaks-parts";
pub const EDIT_ROUTE: &str = "tweaks-edit";
pub const PART_ROUTE: &str = "tweaks-part:";
const DESCRIBE: &str = "describe";
const MODEL_SWITCH: &str = "tweak-model";
const TWEAK_SWITCH: &str = "tweak.";
const ADD: &str = "add.";
const COPY: &str = "copy.";
const REMOVE: &str = "remove.";

fn saved() -> Vec<Tweak> {
    app().map(tweaks::all).unwrap_or_default()
}

fn part_title(name: &str) -> String {
    let title = tweaks::element_title(name);
    let mut letters = title.chars();

    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

pub fn open_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_TWEAKS"),
        "res://ic_mana_magic_wand",
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_TWEAKS_SUBTITLE"))
}

fn add_rows(has_model: bool) -> Vec<Row> {
    let describe = if has_model {
        row(
            DESCRIBE,
            tr("ASTRAL_TWEAK_DESCRIBE"),
            "res://ic_mana_sparkles",
            ROW_ACTION,
        )
        .subtitle(tr("ASTRAL_TWEAK_DESCRIBE_SUBTITLE"))
    } else {
        row(
            DESCRIBE,
            tr("ASTRAL_TWEAK_PASTE"),
            "res://ic_mana_copy",
            ROW_ACTION,
        )
        .subtitle(tr("ASTRAL_TWEAK_PASTE_SUBTITLE"))
    };

    vec![
        describe,
        row(
            PARTS_ROUTE,
            tr("ASTRAL_TWEAK_PICK"),
            "res://ic_mana_list_bullets",
            ROW_LINK,
        ),
    ]
}

pub fn model() -> Page {
    let saved = saved();
    let has_model = tweak_words::available();
    let mut sections = vec![section("", add_rows(has_model))];

    if !saved.is_empty() {
        let mut rows: Vec<Row> = saved
            .iter()
            .map(|tweak| {
                row(
                    &format!("{TWEAK_SWITCH}{}", tweak.code()),
                    &tweak.title(),
                    "",
                    ROW_SWITCH,
                )
                .on(tweak.on)
            })
            .collect();
        rows.push(row(
            EDIT_ROUTE,
            tr("ASTRAL_TWEAK_EDIT"),
            "res://ic_mana_pencil",
            ROW_LINK,
        ));
        sections.push(section(tr("ASTRAL_TWEAKS_YOURS"), rows));
    }

    if has_model {
        sections.push(section(
            "",
            vec![
                row(
                    MODEL_SWITCH,
                    tr("ASTRAL_TWEAK_MODEL"),
                    "res://ic_mana_shield",
                    ROW_SWITCH,
                )
                .subtitle(tr("ASTRAL_TWEAK_MODEL_MESSAGE"))
                .on(tweak_words::allowed()),
            ],
        ));
    }

    page(tr("ASTRAL_TWEAKS"), sections)
}

pub fn parts() -> Page {
    let rows = ELEMENTS
        .iter()
        .map(|element| {
            row(
                &format!("{PART_ROUTE}{}", element.name),
                &part_title(element.name),
                "",
                ROW_LINK,
            )
        })
        .collect();

    page(tr("ASTRAL_TWEAK_PICK"), vec![section("", rows)])
}

pub fn part(name: &str) -> Page {
    let rows = tweaks::element(name)
        .map(|element| element.changes())
        .unwrap_or_default()
        .iter()
        .filter_map(|change| Tweak::new(name, change))
        .map(|tweak| {
            row(
                &format!("{ADD}{}", tweak.code()),
                &tweak.title(),
                "",
                ROW_ACTION,
            )
        })
        .collect();

    page(&part_title(name), vec![section("", rows)])
}

pub fn edit() -> Page {
    let mut rows: Vec<Row> = saved()
        .iter()
        .map(|tweak| {
            row(
                &format!("{COPY}{}", tweak.code()),
                &tweak.title(),
                "res://ic_mana_copy",
                ROW_ACTION,
            )
            .button(
                format!("{REMOVE}{}", tweak.code()),
                tr("ASTRAL_REMOVE"),
                true,
            )
        })
        .collect();

    if rows.is_empty() {
        rows.push(row("none", tr("ASTRAL_TWEAKS_NONE"), "", ROW_INFO));
    }

    page(
        tr("ASTRAL_TWEAK_EDIT"),
        vec![section(tr("ASTRAL_TWEAK_EDIT_NOTE"), rows)],
    )
}

fn take_words(words: &str, changed: &Changed) {
    let words = words.trim();

    if words.is_empty() {
        return;
    }

    if let Some(code) = words.strip_prefix(SHARED_PREFIX) {
        match Tweak::from_code(code) {
            Some(tweak) => tweak_words::offer(tweak, "", changed.clone()),
            None => host::toast(tr("ASTRAL_TWEAK_NOT_UNDERSTOOD"), ""),
        }
    } else if !tweak_words::ask_model(words, changed.clone()) {
        host::toast(tr("ASTRAL_TWEAK_NO_MODEL"), "");
    }
}

fn ask_for_words(changed: Changed) {
    let title = if tweak_words::available() {
        tr("ASTRAL_TWEAK_DESCRIBE")
    } else {
        tr("ASTRAL_TWEAK_PASTE")
    };

    host_reply(
        "editText",
        &json!([title, "", MAX_WORDS]),
        Arc::new(move |words: Option<String>| {
            if let Some(words) = words {
                take_words(&words, &changed);
            }
        }),
    );
}

fn describe(changed: &Changed) {
    if !capable("editText") {
        return;
    }

    let changed = changed.clone();

    if tweak_words::available() && !tweak_words::allowed() {
        tweak_words::ask_permission(move || ask_for_words(changed));
    } else {
        ask_for_words(changed);
    }
}

fn copy(code: &str) {
    host::request(Request::WriteClipboard {
        value: &format!("{SHARED_PREFIX}{code}"),
    });
    host::toast(tr("ASTRAL_TWEAK_COPIED"), "");
}

pub fn action(key: &str, changed: &Changed) -> Option<String> {
    if key.starts_with(PART_ROUTE) || [PARTS_ROUTE, EDIT_ROUTE].contains(&key) {
        return Some(key.to_owned());
    }

    if key == DESCRIBE {
        describe(changed);
    } else if let Some(switch) = key.strip_prefix("switch.") {
        if switch == MODEL_SWITCH {
            tweak_words::allow(!tweak_words::allowed());
        } else if let Some(code) = switch.strip_prefix(TWEAK_SWITCH) {
            let is_on = saved().iter().any(|tweak| tweak.code() == code && tweak.on);
            tweaks::set_on(code, !is_on);
        }
    } else if let Some(tweak) = key.strip_prefix(ADD).and_then(Tweak::from_code) {
        tweaks::add(tweak);
        host::toast(tr("ASTRAL_TWEAK_ADDED"), "");
    } else if let Some(code) = key.strip_prefix(COPY) {
        copy(code);
    } else if let Some(code) = key.strip_prefix(REMOVE) {
        tweaks::remove(code);
    }

    None
}
