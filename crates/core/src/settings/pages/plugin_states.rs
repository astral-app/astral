use serde_json::Value;

use crate::app::{cause_search, recovery};
use crate::settings::model::Row;
use crate::support::translations::{tr, tr_with};

use super::{
    ROW_ACTION, ROW_INFO, conflict_detail, flag, permissions, plugin_enabled, revocation, row,
    string,
};

pub const ATTENTION: &str = "attention";
pub const RESUME: &str = "resume-addons";

/// Why an addon does less than it should, or nothing at all.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Trouble {
    Failed(String),
    Withdrawn(String),
    HeldAfterCrash,
    PausedAtStart,
    PausedForSearch,
    LostSecrets,
    Conflict(String),
    Limited,
}

fn trouble(plugin: &Value) -> Option<Trouble> {
    let on = plugin_enabled(plugin);

    if flag(plugin, "failed") {
        return Some(Trouble::Failed(string(plugin, "error")));
    }

    if let Some(reason) = revocation(plugin) {
        return Some(Trouble::Withdrawn(reason));
    }

    if !on {
        return crate::plugins::crash_holds::is_held(&string(plugin, "id"))
            .then_some(Trouble::HeldAfterCrash);
    }

    if !flag(plugin, "running") && cause_search::searching() {
        return Some(Trouble::PausedForSearch);
    }

    if !flag(plugin, "running") && recovery::paused_at_start() {
        return Some(Trouble::PausedAtStart);
    }

    if flag(plugin, "lostSecrets") {
        return Some(Trouble::LostSecrets);
    }

    conflict_detail(plugin)
        .map(Trouble::Conflict)
        .or_else(|| permissions::any_revoked(plugin).then_some(Trouble::Limited))
}

fn explained(trouble: Trouble) -> String {
    match trouble {
        Trouble::Failed(error) => {
            tr_with("ASTRAL_STOPPED_AFTER_ERRORS_DETAIL", &[("error", error)])
        }
        Trouble::Withdrawn(reason) if !reason.is_empty() => reason,
        Trouble::Withdrawn(_) => tr("ASTRAL_PLUGIN_REVOKED_REASON").to_owned(),
        Trouble::HeldAfterCrash => tr("ASTRAL_ADDON_HELD_AFTER_CRASH").to_owned(),
        Trouble::PausedAtStart => tr("ASTRAL_ADDON_PAUSED_AT_START").to_owned(),
        Trouble::PausedForSearch => tr("ASTRAL_ADDON_OFF_FOR_SEARCH").to_owned(),
        Trouble::LostSecrets => tr("ASTRAL_ADDON_LOST_SECRETS").to_owned(),
        Trouble::Conflict(detail) => detail,
        Trouble::Limited => tr("ASTRAL_ADDON_LIMITED").to_owned(),
    }
}

/// What an addon's card says is wrong. Permissions the person turned off themself only show where they look for trouble.
pub fn explanation(plugin: &Value) -> Option<String> {
    trouble(plugin)
        .filter(|trouble| *trouble != Trouble::Limited || super::filter() == ATTENTION)
        .map(explained)
}

pub fn needs_attention(plugin: &Value) -> bool {
    trouble(plugin).is_some()
}

/// The rows on an addon's own page that say what is wrong, when its switch doesn't already show it.
pub fn rows(plugin: &Value) -> Vec<Row> {
    let Some(trouble) = trouble(plugin) else {
        return Vec::new();
    };

    if matches!(trouble, Trouble::Failed(_)) {
        return Vec::new();
    }

    let resumes = matches!(trouble, Trouble::PausedAtStart | Trouble::PausedForSearch);
    let mut rows = vec![row(
        "trouble",
        &explained(trouble),
        "res://ic_mana_circle_information",
        ROW_INFO,
    )];

    if resumes {
        rows.push(row(
            RESUME,
            tr("ASTRAL_RECOVERY_RESUME"),
            "res://ic_mana_refresh",
            ROW_ACTION,
        ));
    }

    rows
}
