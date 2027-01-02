//! The Updates page, after Unbound's: a status block saying what the last catalog check found, coloured by how
//! it went, and one row per pending addon update with its version jump and an Update button.

use serde_json::{Value, json};

use super::{
    ROW_LINK, added_permissions, astral_update_available, host_text, install_status,
    installed_version, last_catalog_refresh, latest_astral_version, local_time, pending_updates,
    permission_names, row, string, was_undone,
};

use crate::plugins::listing_texts;
use crate::settings::model::Row;

use crate::support::translations::{tr, tr_with};

pub(super) const TITLE: &str = "updates-title";
pub(super) const CAPTION: &str = "updates-caption";
pub(super) const ICON: &str = "updates-icon";
pub(super) const TONE: &str = "updates-tone";

/// The prefix of a pending row's Update button key; the rest is the row's `kind.id` key.
pub(super) const UPDATE_BUTTON: &str = "update.";

enum Status {
    Checking,
    Failed(String),
    Astral(String),
    Addons(usize),
    Current,
}

#[optimize(size)]
fn status() -> Status {
    if host_text("catalogState") == "loading" {
        return Status::Checking;
    }

    let error = host_text("catalogError");

    if !error.is_empty() || host_text("catalogState") == "failed" {
        return Status::Failed(error);
    }

    let latest = latest_astral_version();

    if astral_update_available(&latest) {
        return Status::Astral(latest);
    }

    match pending_updates().len() {
        0 => Status::Current,
        count => Status::Addons(count),
    }
}

#[optimize(size)]
fn checked() -> String {
    match last_catalog_refresh() {
        0 => tr("ASTRAL_UPDATES_NOT_CHECKED").to_owned(),
        seconds => tr_with("ASTRAL_UPDATES_CHECKED", &[("time", local_time(seconds))]),
    }
}

/// The hero's provided values: `TITLE`, `CAPTION`, `ICON` and `TONE`; `Null` for any other name.
#[optimize(size)]
pub(super) fn value(name: &str) -> Value {
    if ![TITLE, CAPTION, ICON, TONE].contains(&name) {
        return Value::Null;
    }

    let status = status();

    let text = match name {
        TITLE => match &status {
            Status::Checking => tr("ASTRAL_CHECKING_FOR_UPDATES").to_owned(),
            Status::Failed(_) => tr("ASTRAL_UPDATES_CHECK_FAILED").to_owned(),
            Status::Astral(latest) => {
                tr_with("ASTRAL_UPDATE_AVAILABLE", &[("version", latest.clone())])
            }
            Status::Addons(count) => {
                tr_with("ASTRAL_UPDATE_COUNT", &[("count", count.to_string())])
            }
            Status::Current => tr("ASTRAL_EVERYTHING_IS_UP_TO_DATE").to_owned(),
        },
        CAPTION => match status {
            Status::Failed(error) if !error.is_empty() => error,
            _ => checked(),
        },
        ICON => match status {
            Status::Checking => "ic_mana_refresh",
            Status::Failed(_) => "ic_mana_warning",
            Status::Astral(_) | Status::Addons(_) => "ic_mana_download",
            Status::Current => "ic_mana_circle_check",
        }
        .to_owned(),
        TONE => match status {
            Status::Checking => "neutral",
            Status::Failed(_) => "critical",
            Status::Astral(_) | Status::Addons(_) => "brand",
            Status::Current => "positive",
        }
        .to_owned(),
        _ => return Value::Null,
    };

    json!(text)
}

/// One row per pending addon update: its kind's icon, name and `vX → vY`, with an Update button until its
/// install starts, then the install's status. More than one adds an Update All row first.
#[optimize(size)]
pub(super) fn addon_rows() -> Vec<Row> {
    let pending = pending_updates();
    let mut rows: Vec<Row> = pending
        .iter()
        .map(|(package, kind)| {
            let identifier = string(package, "id");
            let key = format!("{kind}.{identifier}");

            let icon = if *kind == "theme" {
                "res://ic_mana_paintbrush_thick"
            } else {
                "res://ic_mana_puzzle_piece"
            };

            let installed = installed_version(&identifier, kind).unwrap_or_default();
            let jump = format!("v{installed} → v{}", string(package, "version"));

            let added = added_permissions(package, kind);

            let subtitle = if was_undone(package, kind) {
                format!("{jump}\n{}", tr("ASTRAL_UPDATE_UNDONE"))
            } else if added.is_empty() {
                jump
            } else {
                let asks = tr_with(
                    "ASTRAL_UPDATE_ASKS_FOR",
                    &[("permissions", permission_names(&added))],
                );
                format!("{jump}\n{asks}")
            };

            let built = row(&key, &listing_texts::name(package), icon, ROW_LINK).subtitle(subtitle);

            match install_status(&identifier) {
                Some(status) => match super::progress_picture(&status) {
                    Some(picture) => built.picture_button(
                        format!("{}{key}", super::STOP),
                        super::status_text(&status),
                        picture,
                    ),
                    None => built.detail(super::status_text(&status)),
                },
                None => built.button(format!("{UPDATE_BUTTON}{key}"), tr("ASTRAL_UPDATE"), false),
            }
        })
        .collect();
    rows.splice(0..0, super::sideload::astral_update_rows());

    let installable = pending
        .iter()
        .filter(|(package, kind)| !was_undone(package, kind))
        .count();

    if installable > 1 {
        let title = tr_with("ASTRAL_UPDATE_ALL", &[("count", installable.to_string())]);
        let at = rows.len() - pending.len();
        rows.insert(
            at,
            row("update-all", &title, "res://ic_mana_download", ROW_LINK),
        );
    }

    rows
}
