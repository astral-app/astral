use serde_json::{Value, json};

use super::model::{Page, Row};
use super::pages::{ROW_CHOICE, ROW_LINK, ROW_SELECTED, page, plugin_with_id, row, section};
use crate::discord::entities;
use crate::lua::host::scopes::{self, Mode, Scope};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "plugin-scope:";
pub const ROW: &str = "scope";
pub const PICKER_PREFIX: &str = "scope.";
const MODE_PREFIX: &str = "mode.";

const MODES: [(Mode, &str); 3] = [
    (Mode::Everywhere, "ASTRAL_SCOPE_EVERYWHERE"),
    (Mode::Only, "ASTRAL_SCOPE_ONLY"),
    (Mode::Except, "ASTRAL_SCOPE_EXCEPT"),
];

pub fn summary(scope: &Scope) -> String {
    let places = scope.guilds.len() + scope.channels.len();

    match scope.mode {
        _ if !scope.limits() => tr("ASTRAL_SCOPE_EVERYWHERE").to_owned(),
        Mode::Only => tr_with("ASTRAL_SCOPE_ONLY_COUNT", &[("count", places.to_string())]),
        Mode::Except => tr_with(
            "ASTRAL_SCOPE_EXCEPT_COUNT",
            &[("count", places.to_string())],
        ),
        Mode::Everywhere => tr("ASTRAL_SCOPE_EVERYWHERE").to_owned(),
    }
}

pub fn link_row(identifier: &str) -> Row {
    row(ROW, tr("ASTRAL_SCOPE"), "res://ic_mana_compass", ROW_LINK)
        .detail(summary(&scopes::get(identifier)))
}

fn picker_row(kind: &str, title: &str, icon: &str, count: usize) -> Row {
    let detail_key = match (kind, count) {
        ("guilds", 1) => "ASTRAL_ENTITY_SERVER",
        ("guilds", _) => "ASTRAL_ENTITY_SERVERS",
        (_, 1) => "ASTRAL_ENTITY_CHANNEL",
        _ => "ASTRAL_ENTITY_CHANNELS",
    };

    row(&format!("{PICKER_PREFIX}{kind}"), title, icon, ROW_LINK)
        .detail(tr_with(detail_key, &[("count", count.to_string())]))
}

pub fn model(identifier: &str) -> Option<Page> {
    plugin_with_id(identifier)?;
    let scope = scopes::get(identifier);
    let modes = MODES
        .iter()
        .map(|(mode, title)| {
            let choice = row(
                &format!("{MODE_PREFIX}{}", mode.name()),
                tr(title),
                "",
                if *mode == scope.mode {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            );

            if *mode == Mode::Everywhere {
                choice
            } else {
                choice.subtitle(tr("ASTRAL_SCOPE_NOTE"))
            }
        })
        .collect();
    let mut sections = vec![section(tr("ASTRAL_SCOPE_RUNS"), modes)];

    if scope.mode != Mode::Everywhere {
        sections.push(section(
            tr("ASTRAL_SCOPE_PLACES"),
            vec![
                picker_row(
                    "guilds",
                    tr("ASTRAL_SCOPE_SERVERS"),
                    "res://ic_mana_server",
                    scope.guilds.len(),
                ),
                picker_row(
                    "channels",
                    tr("ASTRAL_SCOPE_CHANNELS"),
                    "res://ic_mana_text",
                    scope.channels.len(),
                ),
            ],
        ));
    }

    Some(page(tr("ASTRAL_SCOPE"), sections))
}

pub fn action(identifier: &str, key: &str) -> Option<String> {
    if let Some(mode) = key.strip_prefix(MODE_PREFIX) {
        let mut scope = scopes::get(identifier);
        scope.mode = Mode::parse(mode);
        scopes::set(identifier, scope);
        return None;
    }

    let kind = key.strip_prefix(PICKER_PREFIX)?;
    Some(super::entity_picker_page::open(
        identifier,
        &format!("{PICKER_PREFIX}{kind}"),
    ))
}

pub fn picker_entry(identifier: &str, key: &str) -> Option<Value> {
    let kind = key.strip_prefix(PICKER_PREFIX)?;
    let scope = scopes::get(identifier);

    let (ids, title) = match kind {
        "guilds" => (&scope.guilds, tr("ASTRAL_SCOPE_SERVERS")),
        "channels" => (&scope.channels, tr("ASTRAL_SCOPE_CHANNELS")),
        _ => return None,
    };

    Some(json!({
        "key": key,
        "entities": kind,
        "title": title,
        "value": entities::joined(ids),
        "maxLength": scopes::MAX_IDS * 21,
    }))
}

pub fn store_picked(identifier: &str, key: &str, ids: &[String]) -> bool {
    let Some(kind) = key.strip_prefix(PICKER_PREFIX) else {
        return false;
    };

    let mut scope = scopes::get(identifier);
    let picked: Vec<String> = ids.iter().take(scopes::MAX_IDS).cloned().collect();

    match kind {
        "guilds" => scope.guilds = picked,
        "channels" => scope.channels = picked,
        _ => return false,
    }

    scopes::set(identifier, scope);
    true
}
