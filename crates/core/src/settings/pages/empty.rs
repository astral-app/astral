//! What the Plugins, Design and Marketplace pages show in place of cards, after Unbound's empty states: a badge
//! and one line, or for a page with nothing installed a title, a nudge and a Browse Marketplace button.

use serde_json::{Value, json};

use super::host_text;
use crate::support::translations::{tr, tr_with};

const SEARCH_ICON: &str = "res://ic_mana_magnifying_glass";
const FILTER_ICON: &str = "res://ic_mana_filters_horizontal";

/// The plural a sentence names a kind of addon by, such as "plugins" in "None of your plugins are enabled."
#[optimize(size)]
pub(super) fn noun(kind: &str) -> String {
    tr(match kind {
        "theme" | "themes" => "ASTRAL_THEMES_NOUN",
        "icon-pack" | "icons" => "ASTRAL_ICONS_NOUN",
        "emoji-pack" | "emoji" => "ASTRAL_EMOJI_NOUN",
        "font-pack" | "fonts" => "ASTRAL_FONTS_NOUN",
        _ => "ASTRAL_PLUGINS_NOUN",
    })
    .into()
}

#[optimize(size)]
fn with_type(key: &'static str, kind: &str) -> String {
    tr_with(key, &[("type", noun(kind))])
}

#[optimize(size)]
fn line(icon: &str, body: &str) -> Value {
    json!({"icon": icon, "body": body})
}

/// Nothing of `kind` is installed: invites the user to the Marketplace.
#[optimize(size)]
pub(super) fn nothing_installed(kind: &str) -> Value {
    json!({
        "icon": "res://ic_mana_puzzle_piece",
        "title": tr("ASTRAL_NO_ADDONS_TITLE"),
        "body": with_type("ASTRAL_NO_ADDONS_BODY", kind),
        "buttonKey": "browse",
        "buttonTitle": tr("ASTRAL_BROWSE_MARKETPLACE"),
        "brand": true,
    })
}

#[optimize(size)]
pub(super) fn no_results() -> Value {
    line(SEARCH_ICON, tr("ASTRAL_EMPTY_RESULTS"))
}

/// The plugin filter left nothing: says which state none of them are in.
#[optimize(size)]
pub(super) fn filtered_out(filter: &str, kind: &str) -> Value {
    let key = if filter == "disabled" {
        "ASTRAL_NO_DISABLED_ADDONS"
    } else {
        "ASTRAL_NO_ENABLED_ADDONS"
    };

    line(FILTER_ICON, &with_type(key, kind))
}

/// The Marketplace list is empty: still loading, failed, filtered out, searched out, or truly empty.
#[optimize(size)]
pub(super) fn marketplace(kind: &str, searching: bool, filtered: bool) -> Value {
    match host_text("catalogState").as_str() {
        "loading" => line("res://ic_mana_refresh", tr("ASTRAL_LOADING_THE_CATALOG")),
        "failed" => json!({
            "icon": "res://ic_mana_circle_x",
            "title": tr("ASTRAL_COULD_NOT_LOAD_THE_CATALOG"),
            "body": host_text("catalogError"),
            "buttonKey": "refresh",
            "buttonTitle": tr("ASTRAL_REFRESH"),
        }),
        _ if searching => no_results(),
        _ if filtered => line(FILTER_ICON, &with_type("ASTRAL_MARKETPLACE_NO_MATCH", kind)),
        _ => line(
            "res://ic_mana_shop",
            &with_type("ASTRAL_MARKETPLACE_EMPTY", kind),
        ),
    }
}
