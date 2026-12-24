use serde_json::{Value, json};

use crate::host::hooks::running_plugins;
use crate::host::{self, MessageAction, Plugin};

pub const COMPOSER: &str = "composer";
pub const MESSAGE_MENU: &str = "message_menu";
const PLACE_TOP: &str = "top";
const PLACE_BEFORE_DELETE: &str = "before_delete";
const PLACE_HIDDEN: &str = "hidden";
const PLACE_DISCORD: &str = "discord";
const STOCK_PREFIX: &str = "discord/";
const STOCK_PLUGIN: &str = "Discord";
const MAX_ITEMS: usize = 256;

fn stock_rows_key() -> String {
    format!("astral.arrange.stock.{MESSAGE_MENU}")
}

fn stock_rows() -> Vec<Value> {
    let mut rows: Vec<Value> = host::stored(&stock_rows_key())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default();
    let known = rows.clone();

    for row in crate::wire::message_menu::seen_native_rows() {
        let stored = rows
            .iter_mut()
            .find(|stored| stored.get("action").and_then(Value::as_str) == Some(&row.action));

        match stored {
            Some(stored) => stored["label"] = json!(row.label),
            None => {
                rows.push(json!({ "action": row.action, "label": row.label, "icon": row.icon }));
            }
        }
    }

    if rows != known {
        host::store(&stock_rows_key(), Value::Array(rows.clone()));
    }

    rows
}

fn stock_items(places: &serde_json::Map<String, Value>) -> Vec<Value> {
    stock_rows()
        .into_iter()
        .filter_map(|row| {
            let action = row.get("action").and_then(Value::as_str)?;
            let id = format!("{STOCK_PREFIX}{action}");

            let place = if hidden(places, &id) {
                PLACE_HIDDEN
            } else {
                PLACE_DISCORD
            };

            Some(json!({
                "place": place,
                "id": id,
                "label": row.get("label").cloned().unwrap_or(Value::Null),
                "icon": row.get("icon").cloned().unwrap_or(Value::Null),
                "plugin": STOCK_PLUGIN,
                "stock": true,
            }))
        })
        .collect()
}

const STOCK_COMPOSER_ANCHOR: &str = "composer.expressions";
const STOCK_COMPOSER_ID: &str = "discord/expressions";

pub fn stock_composer_rank(order: &[String], identifier: &str) -> Option<usize> {
    if !identifier.starts_with(STOCK_COMPOSER_ANCHOR) {
        return None;
    }

    rank(order, STOCK_COMPOSER_ID)
}

fn stock_composer_item() -> Value {
    json!({
        "id": STOCK_COMPOSER_ID,
        "label": "",
        "icon": "res://ic_mana_reaction",
        "plugin": STOCK_PLUGIN,
        "dock": false,
        "stock": true,
    })
}

pub fn sync_stock_menu() {
    let places = places();
    let order = order(MESSAGE_MENU)
        .into_iter()
        .filter_map(|id| {
            id.strip_prefix(STOCK_PREFIX)
                .map(|action| action.as_bytes().to_vec())
        })
        .collect();
    let hidden = places
        .iter()
        .filter(|(_, place)| place.as_str() == Some(PLACE_HIDDEN))
        .filter_map(|(id, _)| {
            id.strip_prefix(STOCK_PREFIX)
                .map(|action| action.as_bytes().to_vec())
        })
        .collect();

    crate::wire::message_menu::set_native_arrangement(order, hidden);
}

fn order_key(kind: &str) -> String {
    format!("astral.arrange.{kind}")
}

fn places_key() -> String {
    format!("astral.arrange.places.{MESSAGE_MENU}")
}

pub fn order(kind: &str) -> Vec<String> {
    host::stored(&order_key(kind))
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

pub fn item_id(plugin: &Plugin, name: &str) -> String {
    format!("{}/{name}", plugin.identifier())
}

fn ids_named<'a>(plugin: &'a Plugin, name: impl Fn(&'a MessageAction) -> &'a str) -> Vec<String> {
    let mut seen: Vec<&str> = Vec::new();
    plugin
        .message_actions
        .iter()
        .map(|action| {
            let name = name(action);
            let repeats = seen.iter().filter(|other| **other == name).count();
            seen.push(name);

            if repeats == 0 {
                item_id(plugin, name)
            } else {
                item_id(plugin, &format!("{name}#{}", repeats + 1))
            }
        })
        .collect()
}

fn label_ids(plugin: &Plugin) -> Vec<String> {
    ids_named(plugin, |action| &action.label)
}

pub fn action_ids(plugin: &Plugin) -> Vec<String> {
    ids_named(plugin, |action| {
        plugin
            .package
            .key_of_text(&action.label)
            .unwrap_or(&action.label)
    })
}

/// Arrangements saved before rows were known by their translation key name them by their label.
pub fn adopt_label_ids(plugins: &[*mut Plugin]) {
    let mut order = order(MESSAGE_MENU);
    let mut places = places();
    let mut adopted = false;

    for &plugin in plugins {
        let plugin = unsafe { &*plugin };

        for (old, new) in label_ids(plugin).into_iter().zip(action_ids(plugin)) {
            if old == new {
                continue;
            }

            if !order.contains(&new)
                && let Some(entry) = order.iter_mut().find(|entry| **entry == old)
            {
                entry.clone_from(&new);
                adopted = true;
            }

            if let Some(place) = places.remove(&old) {
                places.entry(new).or_insert(place);
                adopted = true;
            }
        }
    }

    if adopted {
        host::store(&order_key(MESSAGE_MENU), json!(order));
        host::store(&places_key(), Value::Object(places));
    }
}

pub fn rank(order: &[String], id: &str) -> Option<usize> {
    order.iter().position(|entry| entry == id)
}

pub fn arranged<T>(items: Vec<T>, order: &[String], id: impl Fn(&T) -> Option<String>) -> Vec<T> {
    let ids: Vec<Option<String>> = items.iter().map(&id).collect();
    let slots: Vec<usize> = (0..ids.len())
        .filter(|&index| ids[index].is_some())
        .collect();
    let mut sources = slots.clone();
    sources.sort_by_key(|&slot| {
        let natural = slots.iter().position(|&at| at == slot).unwrap_or(0);
        ids[slot]
            .as_deref()
            .and_then(|id| rank(order, id))
            .unwrap_or(order.len() + natural)
    });
    let mut cells: Vec<Option<T>> = items.into_iter().map(Some).collect();
    let mut next = sources.into_iter();
    (0..cells.len())
        .filter_map(|index| {
            let source = if ids[index].is_some() {
                next.next().unwrap_or(index)
            } else {
                index
            };

            cells[source].take()
        })
        .collect()
}

fn places() -> serde_json::Map<String, Value> {
    host::stored(&places_key())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

pub fn before_delete(places: &serde_json::Map<String, Value>, id: &str, natural: bool) -> bool {
    match places.get(id).and_then(Value::as_str) {
        Some(PLACE_BEFORE_DELETE) => true,
        Some(PLACE_TOP) => false,
        _ => natural,
    }
}

pub fn hidden(places: &serde_json::Map<String, Value>, id: &str) -> bool {
    places.get(id).and_then(Value::as_str) == Some(PLACE_HIDDEN)
}

pub fn message_places() -> serde_json::Map<String, Value> {
    places()
}

fn place_name(before_delete: bool) -> &'static str {
    if before_delete {
        PLACE_BEFORE_DELETE
    } else {
        PLACE_TOP
    }
}

fn sorted(items: Vec<Value>, kind: &str) -> Vec<Value> {
    arranged(items, &order(kind), |item| {
        item.get("id").and_then(Value::as_str).map(str::to_owned)
    })
}

pub fn dock_size() -> usize {
    running_plugins()
        .iter()
        .map(|&plugin| {
            let plugin = unsafe { &*plugin };
            plugin
                .composer_buttons
                .iter()
                .filter(|button| host::composer_in_pill(plugin.identifier(), &button.key))
                .count()
        })
        .sum()
}

pub fn items(kind: &str) -> Vec<Value> {
    let plugins = running_plugins();

    let items: Vec<Value> = match kind {
        COMPOSER => plugins
            .iter()
            .flat_map(|&plugin| {
                let plugin = unsafe { &*plugin };
                plugin.composer_buttons.iter().map(move |button| {
                    json!({
                        "id": item_id(plugin, &button.key),
                        "label": button.label,
                        "icon": button.icon,
                        "plugin": plugin.package.name,
                        "dock": host::composer_in_pill(plugin.identifier(), &button.key),
                    })
                })
            })
            .chain(std::iter::once(stock_composer_item()))
            .collect(),
        MESSAGE_MENU => {
            adopt_label_ids(&plugins);
            let places = places();
            let stock = stock_items(&places);
            plugins
                .iter()
                .flat_map(|&plugin| {
                    let plugin = unsafe { &*plugin };
                    let places = places.clone();
                    plugin.message_actions.iter().zip(action_ids(plugin)).map(
                        move |(action, id): (&MessageAction, String)| {
                            let place = if hidden(&places, &id) {
                                PLACE_HIDDEN
                            } else {
                                place_name(before_delete(&places, &id, action.before_delete))
                            };

                            json!({
                                "place": place,
                                "id": id,
                                "label": action.label,
                                "icon": action.icon,
                                "plugin": plugin.package.name,
                            })
                        },
                    )
                })
                .chain(stock)
                .collect()
        }
        _ => Vec::new(),
    };

    sorted(items, kind)
}

pub fn set(kind: &str, items: &[Value]) -> Result<(), String> {
    if kind != COMPOSER && kind != MESSAGE_MENU {
        return Err(format!("unknown arrangement {kind}"));
    }

    if items.len() > MAX_ITEMS {
        return Err(format!("at most {MAX_ITEMS} items"));
    }

    let ids: Vec<Value> = items
        .iter()
        .filter_map(|item| item.get("id").and_then(Value::as_str))
        .map(|id| Value::String(id.to_owned()))
        .collect();
    host::store(&order_key(kind), Value::Array(ids));

    if kind == MESSAGE_MENU {
        let mut stored = places();

        for item in items {
            let (Some(id), Some(place)) = (
                item.get("id").and_then(Value::as_str),
                item.get("place").and_then(Value::as_str),
            ) else {
                continue;
            };

            let stock = id.starts_with(STOCK_PREFIX);

            let allowed = if stock {
                [PLACE_DISCORD, PLACE_HIDDEN].contains(&place)
            } else {
                [PLACE_TOP, PLACE_BEFORE_DELETE, PLACE_HIDDEN].contains(&place)
            };

            if allowed {
                stored.insert(id.to_owned(), Value::String(place.to_owned()));
            }
        }

        host::store(&places_key(), Value::Object(stored));
        sync_stock_menu();
    } else {
        for item in items {
            let (Some(id), Some(dock)) = (
                item.get("id").and_then(Value::as_str),
                item.get("dock").and_then(Value::as_bool),
            ) else {
                continue;
            };

            if id.starts_with(STOCK_PREFIX) {
                continue;
            }

            if let Some((plugin, key)) = id.split_once('/') {
                host::set_composer_in_pill(plugin, key, dock);
            }
        }
    }

    host::platform(crate::host::platform_call::Call::RefreshDecorations);
    Ok(())
}
