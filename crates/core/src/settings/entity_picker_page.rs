use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::model::{Page, Row};

use super::pages::{
    ROW_ACTION, ROW_INFO, ROW_LINK, capable, host, host_reply, page, plugin_with_id, row, section,
    text_setting_for,
};

use crate::discord::entities;
use crate::support::host_callback::Changed;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "plugin-entities:";
const RESULTS: usize = 25;
const QUERY_LIMIT: usize = 64;
const SEARCH_ICON: &str = "res://ic_mana_magnifying_glass";
const ADD_PREFIX: &str = "add.";
const REMOVE_PREFIX: &str = "remove.";

static QUERY: Mutex<String> = Mutex::new(String::new());

#[optimize(size)]
fn query() -> String {
    QUERY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[optimize(size)]
fn set_query(text: &str) {
    *QUERY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = text.trim().to_owned();
}

#[optimize(size)]
fn text(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[optimize(size)]
fn target(route: &str) -> Option<(&str, &str)> {
    route.rsplit_once(':')
}

#[optimize(size)]
fn setting(identifier: &str, key: &str) -> Option<Value> {
    if let Some(entry) = super::plugin_scope_page::picker_entry(identifier, key) {
        return Some(entry);
    }

    if let Some(entry) = super::exceptions_page::picker_entry(identifier, key) {
        return Some(entry);
    }

    text_setting_for(&plugin_with_id(identifier)?, key)
        .filter(|entry| !text(entry, "entities").is_empty())
}

#[optimize(size)]
fn count_detail(kind: &str, count: usize) -> String {
    let key = match kind {
        "users" => "ASTRAL_ENTITY_USERS",
        "channels" => "ASTRAL_ENTITY_CHANNELS",
        "guilds" => "ASTRAL_ENTITY_SERVERS",
        _ => "ASTRAL_ENTITY_ROLES",
    };

    tr_with(key, &[("count", count.to_string())])
}

#[optimize(size)]
pub fn row_for(entry: &Value) -> Row {
    let key = text(entry, "key");
    let count = entities::ids(&text(entry, "value")).len();
    let icon = text(entry, "icon");
    row(
        &format!("entities.{key}"),
        &text(entry, "title"),
        if icon.is_empty() {
            "res://ic_mana_user_plus"
        } else {
            &icon
        },
        ROW_LINK,
    )
    .detail(count_detail(&text(entry, "entities"), count))
}

#[optimize(size)]
fn entity_row(prefix: &str, entity: &Value, kind: i64) -> Row {
    let result = row(
        &format!("{prefix}{}", text(entity, "id")),
        &text(entity, "name"),
        &text(entity, "image"),
        kind,
    );
    result.subtitle(text(entity, "detail"))
}

#[optimize(size)]
fn unknown(id: &str) -> Value {
    json!({ "id": id, "name": tr("ASTRAL_ENTITY_UNKNOWN"), "detail": id, "image": "res://ic_mana_circle_question" })
}

#[optimize(size)]
pub fn model(route: &str) -> Option<Page> {
    let (identifier, key) = target(route)?;
    let entry = setting(identifier, key)?;
    let kind = text(&entry, "entities");
    let selected = entities::ids(&text(&entry, "value"));
    let query = query();
    let search =
        row("search", tr("ASTRAL_SEARCH"), SEARCH_ICON, ROW_LINK).detail(if query.is_empty() {
            tr("ASTRAL_ENTITY_SEARCH").to_owned()
        } else {
            query.clone()
        });
    let mut sections = vec![section(tr("ASTRAL_SEARCH"), vec![search])];

    if !query.is_empty() {
        let mut results: Vec<Row> = entities::search(&kind, &query, RESULTS)
            .iter()
            .filter(|entity| !selected.contains(&text(entity, "id")))
            .map(|entity| entity_row(ADD_PREFIX, entity, ROW_ACTION))
            .collect();

        if results.is_empty()
            && crate::discord::cache::snowflake(&query)
            && !selected.contains(&query)
        {
            results.push(entity_row(ADD_PREFIX, &unknown(&query), ROW_ACTION));
        }

        if results.is_empty() {
            results.push(row("none", tr("ASTRAL_NO_MATCHES"), "", ROW_INFO));
        }

        sections.push(section(tr("ASTRAL_ENTITY_ADD"), results));
    }

    let chosen: Vec<Row> = selected
        .iter()
        .map(|id| {
            let entity = entities::resolve(&kind, id).unwrap_or_else(|| unknown(id));
            entity_row(REMOVE_PREFIX, &entity, ROW_LINK).detail(tr("ASTRAL_ENTITY_REMOVE"))
        })
        .collect();

    let chosen = if chosen.is_empty() {
        vec![row("empty", tr("ASTRAL_ENTITY_EMPTY"), "", ROW_INFO)]
    } else {
        chosen
    };

    sections.push(section(&text(&entry, "title"), chosen));
    Some(page(&text(&entry, "title"), sections))
}

#[optimize(size)]
fn store(identifier: &str, key: &str, ids: &[String]) {
    if super::plugin_scope_page::store_picked(identifier, key, ids)
        || super::exceptions_page::store_picked(identifier, key, ids)
    {
        return;
    }

    host("setText", &json!([identifier, key, entities::joined(ids)]));
}

#[optimize(size)]
pub fn action(route: &str, key: &str, changed: &Changed) -> Option<String> {
    let (identifier, setting_key) = target(route)?;
    let entry = setting(identifier, setting_key)?;
    let mut ids = entities::ids(&text(&entry, "value"));
    let maximum = entry
        .get("maxLength")
        .and_then(Value::as_u64)
        .unwrap_or(8192) as usize;

    if key == "search" && capable("editText") {
        let changed = changed.clone();
        host_reply(
            "editText",
            &json!([tr("ASTRAL_SEARCH"), query(), QUERY_LIMIT]),
            Arc::new(move |edited: Option<String>| {
                if let Some(edited) = edited {
                    set_query(&edited);
                }

                changed();
            }),
        );
    } else if let Some(id) = key.strip_prefix(ADD_PREFIX) {
        ids.push(id.to_owned());

        if entities::joined(&ids).len() <= maximum {
            store(identifier, setting_key, &ids);
            set_query("");
        }

        changed();
    } else if let Some(id) = key.strip_prefix(REMOVE_PREFIX) {
        ids.retain(|existing| existing != id);
        store(identifier, setting_key, &ids);
        changed();
    }

    None
}

#[optimize(size)]
pub fn open(identifier: &str, key: &str) -> String {
    set_query("");
    format!("{ROUTE}{identifier}:{key}")
}
