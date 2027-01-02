//! The Sort & Filter sheets of the Plugins and Marketplace pages, after Unbound's: a centred title with Reset
//! trailing it once anything differs from the defaults, then one Discord table group of radio rows per setting,
//! the picked row checked and every pick applied at once.

use std::sync::Arc;

use serde_json::{Value, json};

use super::{option_lock, plugin_enabled, selected_option, user_plugins};
use crate::support::translations::{tr, tr_with};

const OPTIONS_SHEET: u64 = crate::app::star_prompt::SHEET - 1;
const OPTION_ROW_FILL: u32 = 0x1AFF_FFFF;
const OPTION_RESET: &str = "reset:";
const OPTION_GROUP_RADIUS: u32 = 16;
const OPTION_LABEL_SIZE: u32 = 16;
const OPTION_TITLE_SIZE: u32 = 18;
const HIDDEN: &str = "#00000000";

struct OptionGroup<'a> {
    title: &'static str,
    setting: &'a str,
    fallback: &'a str,
    options: Vec<(&'a str, String, Option<usize>)>,
}

/// One radio row of a Discord table group: the label, its count muted after it, and a checkmark that only
/// shows on the picked row so picking never shifts the layout.
#[optimize(size)]
pub(super) fn option_row(action: &str, label: &str, count: Option<usize>, selected: bool) -> Value {
    let mut text = json!({"type": "text", "text": label, "size": OPTION_LABEL_SIZE, "grow": true});

    if let Some(count) = count.map(|count| count.to_string())
        && let Some(at) = label.rfind(&count)
    {
        let from = label[..at].encode_utf16().count();
        text["runs"] = json!([{"from": from, "to": from + count.len(), "style": "muted"}]);
    }

    let check = json!({"type": "icon", "name": "checkmark_large_bold", "color": if selected { "primary" } else { HIDDEN }});
    json!({"type": "row", "background": HIDDEN, "radius": 0, "padding": 16, "action": action, "items": [text, check]})
}

/// The sheet's title centred like Discord's sheet header, with Reset trailing it once a pick differs from
/// its default.
#[optimize(size)]
fn options_header(groups: &[OptionGroup]) -> Value {
    let changed = groups
        .iter()
        .any(|group| selected_option(group.setting, group.fallback) != group.fallback);
    let mut trailing = Vec::new();

    if changed {
        let settings: Vec<&str> = groups.iter().map(|group| group.setting).collect();
        trailing.push(json!({
            "type": "text",
            "text": tr("ASTRAL_RESET"),
            "color": "link",
            "bold": true,
            "align": "end",
            "action": format!("{OPTION_RESET}{}", settings.join(",")),
        }));
    }

    json!({"type": "row", "items": [
        {"type": "column", "items": []},
        {"type": "text", "text": tr("ASTRAL_SORT_AND_FILTER"), "size": OPTION_TITLE_SIZE, "bold": true},
        {"type": "column", "items": trailing},
    ]})
}

#[optimize(size)]
fn options_spec(groups: &[OptionGroup]) -> Value {
    let mut items = Vec::new();

    for group in groups {
        let current = selected_option(group.setting, group.fallback);
        let mut rows = Vec::new();

        for (value, label, count) in &group.options {
            if !rows.is_empty() {
                rows.push(json!({"type": "divider"}));
            }

            rows.push(option_row(
                &format!("{}.{value}", group.setting),
                label,
                *count,
                current == *value,
            ));
        }

        items.push(json!({"type": "heading", "text": tr(group.title)}));
        items.push(json!({
            "type": "column",
            "spacing": 0,
            "background": OPTION_ROW_FILL,
            "radius": OPTION_GROUP_RADIUS,
            "padding": 0,
            "items": rows,
        }));
    }

    json!({"compact": true, "header": [options_header(groups)], "items": items})
}

#[optimize(size)]
fn choose_option(action: &str) -> bool {
    let Some((setting, value)) = action.rsplit_once('.') else {
        return false;
    };

    let Some(lock) = option_lock(setting) else {
        return false;
    };

    *lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = value.to_owned();
    true
}

#[optimize(size)]
fn reset_options(action: &str) -> bool {
    let Some(settings) = action.strip_prefix(OPTION_RESET) else {
        return false;
    };

    for lock in settings.split(',').filter_map(option_lock) {
        lock.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }

    true
}

/// Opens the Sort & Filter sheet for the Marketplace or Plugins page and rebuilds it, and the page behind it,
/// after every pick.
#[optimize(size)]
pub(super) fn open(marketplace: bool) {
    let build: fn() -> Value = if marketplace {
        market_options
    } else {
        plugin_options
    };

    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if ended || !(reset_options(action) || choose_option(action)) {
                return;
            }

            crate::app::phoenix_sheets::update(OPTIONS_SHEET, &build());
            crate::settings::navigator::refresh();
        });
    crate::app::phoenix_sheets::open(OPTIONS_SHEET, &build(), events);
}

#[optimize(size)]
fn plugin_options() -> Value {
    let plugins = user_plugins();
    let enabled = plugins
        .iter()
        .filter(|plugin| plugin_enabled(plugin))
        .count();
    let disabled = plugins.len() - enabled;
    let troubled = plugins
        .iter()
        .filter(|plugin| super::plugin_states::needs_attention(plugin))
        .count();

    let counted = |key: &'static str, amount: usize| {
        (tr_with(key, &[("count", amount.to_string())]), Some(amount))
    };

    let option = |value, (label, count)| (value, label, count);
    options_spec(&[
        OptionGroup {
            title: "ASTRAL_SORT_BY",
            setting: "plugins.sort",
            fallback: "name",
            options: vec![
                ("name", tr("ASTRAL_SORT_NAME").into(), None),
                ("enabled", tr("ASTRAL_SORT_ENABLED_FIRST").into(), None),
                ("author", tr("ASTRAL_SORT_AUTHOR").into(), None),
            ],
        },
        OptionGroup {
            title: "ASTRAL_FILTER_BY",
            setting: "plugins.filter",
            fallback: "all",
            options: vec![
                option("all", counted("ASTRAL_FILTER_ALL", plugins.len())),
                option("enabled", counted("ASTRAL_FILTER_ENABLED", enabled)),
                option("disabled", counted("ASTRAL_FILTER_DISABLED", disabled)),
                option(
                    super::plugin_states::ATTENTION,
                    counted("ASTRAL_FILTER_ATTENTION", troubled),
                ),
            ],
        },
    ])
}

#[optimize(size)]
fn market_options() -> Value {
    options_spec(&[
        OptionGroup {
            title: "ASTRAL_SORT_BY",
            setting: "market.sort",
            fallback: "popular",
            options: vec![
                ("popular", tr("ASTRAL_SORT_POPULAR").into(), None),
                ("rating", tr("ASTRAL_SORT_RATING").into(), None),
                ("name", tr("ASTRAL_SORT_NAME").into(), None),
                ("newest", tr("ASTRAL_SORT_NEWEST").into(), None),
            ],
        },
        OptionGroup {
            title: "ASTRAL_FILTER_BY",
            setting: "market.filter",
            fallback: "all",
            options: vec![
                ("all", tr("ASTRAL_MARKET_FILTER_ALL").into(), None),
                (
                    "installed",
                    tr("ASTRAL_MARKET_FILTER_INSTALLED").into(),
                    None,
                ),
                (
                    "available",
                    tr("ASTRAL_MARKET_FILTER_AVAILABLE").into(),
                    None,
                ),
                ("new", tr("ASTRAL_MARKET_FILTER_NEW").into(), None),
                (
                    "following",
                    tr("ASTRAL_MARKET_FILTER_FOLLOWING").into(),
                    None,
                ),
            ],
        },
    ])
}
