use serde_json::{Value, json};

use super::model::{Page, Row};

use super::pages::{
    ROW_CHOICE, ROW_LINK, ROW_NUMBER, ROW_SELECTED, ROW_SWITCH, page, plugin_with_id, row, section,
    value_rows, value_text,
};

use crate::discord::entities;
use crate::lua::host::exceptions::{self, Exception, Hours, State, Target};
use crate::lua::host::scopes;
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "plugin-exceptions:";
pub const EDIT_ROUTE: &str = "plugin-exception:";
const ROW: &str = "exceptions";
const EDIT_PREFIX: &str = "exception.";
const ADD_PREFIX: &str = "add.";
const STATE_PREFIX: &str = "state.";
const ANY_STATE: &str = "any";
const HOURS: &str = "hours";
const FROM: &str = "number.from";
const TO: &str = "number.to";
const REMOVE: &str = "remove";
const GUILDS: &str = "guilds";
const CHANNELS: &str = "channels";
const MINUTES_PER_STEP: u32 = 15;
const STEPS_PER_DAY: u32 = 24 * 60 / MINUTES_PER_STEP;

const FIRST_HOURS: Hours = Hours {
    from: 22 * 60,
    to: 7 * 60,
};

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().unwrap_or_default()
}

fn list(plugin: &Value, field: &str) -> Vec<Value> {
    plugin[field].as_array().cloned().unwrap_or_default()
}

fn settings(plugin: &Value) -> Vec<Value> {
    let mut settings: Vec<Value> = ["switches", "textSettings"]
        .iter()
        .flat_map(|kind| list(plugin, kind))
        .filter(|entry| !text(entry, "key").contains('.'))
        .collect();
    settings.sort_by_key(|entry| entry["order"].as_i64());

    settings
}

fn route_to(identifier: &str, name: &str) -> String {
    format!("{EDIT_ROUTE}{identifier}:{name}")
}

fn clock(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn state_title(state: State) -> &'static str {
    tr(match state {
        State::Light => "ASTRAL_EXCEPTION_LIGHT",
        State::Dark => "ASTRAL_EXCEPTION_DARK",
        State::SavingPower => "ASTRAL_EXCEPTION_SAVING_POWER",
    })
}

fn places(exception: &Exception) -> Option<String> {
    let mut named = exception
        .guilds
        .iter()
        .map(|id| (GUILDS, id))
        .chain(exception.channels.iter().map(|id| (CHANNELS, id)));
    let (kind, id) = named.next()?;
    let name = entities::resolve(kind, id)
        .map(|entity| text(&entity, "name").to_owned())
        .unwrap_or_else(|| tr("ASTRAL_ENTITY_UNKNOWN").to_owned());

    Some(match named.count() {
        0 => name,
        more => tr_with(
            "ASTRAL_EXCEPTION_AND_MORE",
            &[("name", name), ("count", more.to_string())],
        ),
    })
}

/// When an exception applies, in words.
fn summary(exception: &Exception) -> String {
    let parts: Vec<String> = places(exception)
        .into_iter()
        .chain(exception.state.map(|state| state_title(state).to_owned()))
        .chain(
            exception
                .hours
                .map(|hours| format!("{} – {}", clock(hours.from), clock(hours.to))),
        )
        .collect();

    if parts.is_empty() {
        tr("ASTRAL_EXCEPTION_NEVER").to_owned()
    } else {
        parts.join(", ")
    }
}

fn value_of(entry: &Value) -> String {
    if text(entry, "entities").is_empty() {
        value_text(entry)
    } else {
        super::entity_picker_page::row_for(entry).detail
    }
}

pub fn link_row(plugin: &Value) -> Option<Row> {
    if settings(plugin).is_empty() {
        return None;
    }

    let link = row(
        ROW,
        tr("ASTRAL_EXCEPTIONS"),
        "res://ic_mana_compass",
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_EXCEPTIONS_SUBTITLE"));
    let count = list(plugin, "exceptions").len();

    Some(if count > 0 {
        link.detail(count.to_string())
    } else {
        link
    })
}

/// Names the exception that stands in for a setting right now, and leads to it.
pub fn applying_row(entry: &Value) -> Option<Row> {
    let name = entry["applying"].as_str()?;

    Some(
        row(
            &format!("{EDIT_PREFIX}{name}"),
            tr("ASTRAL_EXCEPTION_APPLIES"),
            "res://ic_mana_compass",
            ROW_LINK,
        )
        .subtitle(tr("ASTRAL_EXCEPTION_APPLIES_SUBTITLE")),
    )
}

pub fn link(identifier: &str, key: &str) -> Option<String> {
    if key == ROW {
        return Some(format!("{ROUTE}{identifier}"));
    }

    key.strip_prefix(EDIT_PREFIX)
        .map(|name| route_to(identifier, name))
}

pub fn model(identifier: &str) -> Option<Page> {
    let plugin = plugin_with_id(identifier)?;
    let applying: Vec<Value> = settings(&plugin)
        .iter()
        .map(|entry| entry["applying"].clone())
        .collect();
    let existing: Vec<Row> = list(&plugin, "exceptions")
        .iter()
        .map(|entry| {
            let summary = summary(&Exception::read(&entry["conditions"]));

            row(
                &format!("{EDIT_PREFIX}{}", text(entry, "key")),
                text(entry, "title"),
                "",
                ROW_LINK,
            )
            .subtitle(if applying.contains(&entry["key"]) {
                tr_with("ASTRAL_EXCEPTION_NOW", &[("when", summary)])
            } else {
                summary
            })
            .detail(value_of(entry))
        })
        .collect();
    let addable: Vec<Row> = settings(&plugin)
        .iter()
        .map(|entry| {
            row(
                &format!("{ADD_PREFIX}{}", text(entry, "key")),
                text(entry, "title"),
                "",
                ROW_LINK,
            )
        })
        .collect();
    let mut sections = Vec::new();

    if !existing.is_empty() {
        sections.push(section(tr("ASTRAL_EXCEPTIONS"), existing));
    }

    sections.push(section(tr("ASTRAL_EXCEPTION_ADD"), addable));

    Some(page(tr("ASTRAL_EXCEPTIONS"), sections))
}

/// What a new exception starts with: a switch the other way round, anything else as it is.
fn first_value(entry: &Value) -> Value {
    if entry["maxLength"].is_null()
        && entry["number"] != json!(true)
        && list(entry, "options").is_empty()
    {
        json!(entry["on"] != json!(true))
    } else {
        entry["value"].clone()
    }
}

pub fn action(identifier: &str, key: &str) -> Option<String> {
    let Some(setting) = key.strip_prefix(ADD_PREFIX) else {
        return link(identifier, key);
    };

    let entry = settings(&plugin_with_id(identifier)?)
        .into_iter()
        .find(|entry| text(entry, "key") == setting)?;
    let index = exceptions::add(identifier, setting, first_value(&entry))?;

    Some(route_to(
        identifier,
        &exceptions::target_name(index, setting),
    ))
}

fn find(identifier: &str, name: &str) -> Option<(Value, Exception)> {
    let entry = list(&plugin_with_id(identifier)?, "exceptions")
        .into_iter()
        .find(|entry| text(entry, "key") == name)?;
    let exception = Exception::read(&entry["conditions"]);

    Some((entry, exception))
}

fn place_row(kind: &str, title: &'static str, icon: &str, ids: &[String]) -> Row {
    let count = if kind == GUILDS {
        "ASTRAL_ENTITY_SERVERS"
    } else {
        "ASTRAL_ENTITY_CHANNELS"
    };

    row(kind, tr(title), icon, ROW_LINK).detail(tr_with(count, &[("count", ids.len().to_string())]))
}

fn state_rows(chosen: Option<State>) -> Vec<Row> {
    core::iter::once(None)
        .chain(State::ALL.into_iter().map(Some))
        .map(|state| {
            row(
                &format!("{STATE_PREFIX}{}", state.map_or(ANY_STATE, State::name)),
                state.map_or_else(|| tr("ASTRAL_EXCEPTION_ANY_STATE"), state_title),
                "",
                if state == chosen {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            )
        })
        .collect()
}

fn hour_rows(hours: Option<Hours>) -> Vec<Row> {
    let limited = row(
        HOURS,
        tr("ASTRAL_EXCEPTION_HOURS"),
        "res://ic_mana_clock",
        ROW_SWITCH,
    )
    .on(hours.is_some());

    let minute_row = |key: &str, title: &'static str, minute: u32| {
        row(key, tr(title), "", ROW_NUMBER)
            .detail(clock(minute))
            .stepper(STEPS_PER_DAY - 1, minute / MINUTES_PER_STEP)
    };

    core::iter::once(limited)
        .chain(hours.into_iter().flat_map(|hours| {
            [
                minute_row(FROM, "ASTRAL_EXCEPTION_FROM", hours.from),
                minute_row(TO, "ASTRAL_EXCEPTION_TO", hours.to),
            ]
        }))
        .collect()
}

pub fn edit_model(target: &str) -> Option<Page> {
    let (identifier, name) = target.rsplit_once(':')?;

    let Some((entry, exception)) = find(identifier, name) else {
        return model(identifier);
    };

    let title = text(&entry, "title");
    let place_rows = vec![
        place_row(
            GUILDS,
            "ASTRAL_SCOPE_SERVERS",
            "res://ic_mana_server",
            &exception.guilds,
        ),
        place_row(
            CHANNELS,
            "ASTRAL_SCOPE_CHANNELS",
            "res://ic_mana_text",
            &exception.channels,
        ),
    ];
    let remove = row(
        REMOVE,
        tr("ASTRAL_EXCEPTION_REMOVE"),
        "res://ic_mana_trash",
        ROW_LINK,
    );

    Some(page(
        title,
        vec![
            section(title, value_rows(&entry)),
            section(tr("ASTRAL_EXCEPTION_WHERE"), place_rows),
            section(tr("ASTRAL_EXCEPTION_WHILE"), state_rows(exception.state)),
            section(tr("ASTRAL_EXCEPTION_WHEN"), hour_rows(exception.hours)),
            section(tr("ASTRAL_MANAGE"), vec![remove]),
        ],
    ))
}

fn stepped(key: &str, name: &str) -> Option<u32> {
    let step: u32 = key.strip_prefix(name)?.strip_prefix('=')?.parse().ok()?;

    Some(step.min(STEPS_PER_DAY - 1) * MINUTES_PER_STEP)
}

/// Handles a press on the page of one exception. Gives back the plugin when the press is on the setting's own rows.
pub fn edit_action<'a>(target: &'a str, key: &str) -> Result<Option<String>, &'a str> {
    let Some((identifier, name)) = target.rsplit_once(':') else {
        return Ok(None);
    };

    let Some(exception) = exceptions::target(name) else {
        return Ok(None);
    };

    let edit = |change: &dyn Fn(&mut Exception)| exceptions::change(identifier, exception, change);

    if key == GUILDS || key == CHANNELS {
        let picker = format!("{name}@{key}");
        return Ok(Some(super::entity_picker_page::open(identifier, &picker)));
    } else if key == REMOVE {
        exceptions::remove(identifier, exception);
        return Ok(Some("..".to_owned()));
    } else if let Some(state) = key.strip_prefix(STATE_PREFIX) {
        edit(&|exception| exception.state = State::parse(state));
    } else if key.strip_prefix("switch.") == Some(HOURS) {
        edit(&|exception| {
            exception.hours = match exception.hours {
                Some(_) => None,
                None => Some(FIRST_HOURS),
            };
        });
    } else if let Some(from) = stepped(key, FROM) {
        edit(&|exception| {
            exception.hours = exception.hours.map(|hours| Hours { from, ..hours });
        });
    } else if let Some(to) = stepped(key, TO) {
        edit(&|exception| {
            exception.hours = exception.hours.map(|hours| Hours { to, ..hours });
        });
    } else {
        return Err(identifier);
    }

    Ok(None)
}

fn picked(key: &str) -> Option<(&str, Target<'_>, &str)> {
    let (name, kind) = key.rsplit_once('@')?;

    matches!(kind, GUILDS | CHANNELS)
        .then(|| Some((name, exceptions::target(name)?, kind)))
        .flatten()
}

pub fn picker_entry(identifier: &str, key: &str) -> Option<Value> {
    let (name, _, kind) = picked(key)?;
    let (_, exception) = find(identifier, name)?;

    let (ids, title) = if kind == GUILDS {
        (&exception.guilds, "ASTRAL_SCOPE_SERVERS")
    } else {
        (&exception.channels, "ASTRAL_SCOPE_CHANNELS")
    };

    Some(json!({
        "key": key,
        "entities": kind,
        "title": tr(title),
        "value": entities::joined(ids),
        "maxLength": scopes::MAX_IDS * 21,
    }))
}

pub fn store_picked(identifier: &str, key: &str, ids: &[String]) -> bool {
    let Some((_, target, kind)) = picked(key) else {
        return false;
    };

    let chosen: Vec<String> = ids.iter().take(scopes::MAX_IDS).cloned().collect();

    exceptions::change(identifier, target, |exception| {
        if kind == GUILDS {
            exception.guilds = chosen;
        } else {
            exception.channels = chosen;
        }
    });

    true
}
