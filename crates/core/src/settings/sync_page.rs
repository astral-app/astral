use crate::support::question::Question;

use super::model::{Page, Row};

use super::pages::sync_lock;

use super::pages::{
    ROW_ACTION, ROW_CHOICE, ROW_DANGER, ROW_INFO, ROW_LINK, ROW_SELECTED, ROW_SWITCH, local_time,
    mana_asset, page, row, section,
};

use crate::app::cloud::{self, Mode, Pending, account, device::KindSummary, merge::Strategy};
use crate::support::translations::{tr, tr_with};

pub const ROUTE: &str = "sync";
const LISTED_IDS: usize = 3;
const STORAGE_ROW: &str = "cloud-storage.";

const KIND_ROWS: [(&str, &str, &str); 8] = [
    ("plugins", "ASTRAL_PLUGINS", "PuzzlePieceIcon"),
    ("themes", "ASTRAL_THEMES", "PaintPaletteIcon"),
    ("icon-packs", "ASTRAL_ICON_PACKS", "ImageIcon"),
    ("emoji-packs", "ASTRAL_EMOJI_PACKS", "ReactionIcon"),
    ("font-packs", "ASTRAL_FONTS", "LettersIcon"),
    ("sound-packs", "ASTRAL_SOUNDS", "MusicIcon"),
    ("shaders", "ASTRAL_SHADERS", "SparklesIcon"),
    ("bundles", "ASTRAL_BUNDLES", "MagicWandIcon"),
];

const MODES: [(Mode, &str, &str, &str); 3] = [
    (
        Mode::TwoWay,
        "ASTRAL_CLOUD_SYNC_MODE_TWO_WAY",
        "ASTRAL_CLOUD_SYNC_MODE_TWO_WAY_DESC",
        "ArrowsUpDownIcon",
    ),
    (
        Mode::Download,
        "ASTRAL_CLOUD_SYNC_MODE_DOWNLOAD",
        "ASTRAL_CLOUD_SYNC_MODE_DOWNLOAD_DESC",
        "DownloadIcon",
    ),
    (
        Mode::Upload,
        "ASTRAL_CLOUD_SYNC_MODE_UPLOAD",
        "ASTRAL_CLOUD_SYNC_MODE_UPLOAD_DESC",
        "UploadIcon",
    ),
];

const FIRST_SYNC_CHOICES: [(&str, &str, &str, &str); 3] = [
    (
        "pull",
        "ASTRAL_CLOUD_SYNC_CHOICE_PULL",
        "ASTRAL_CLOUD_SYNC_CHOICE_PULL_DESC",
        "CloudDownloadIcon",
    ),
    (
        "merge",
        "ASTRAL_CLOUD_SYNC_CHOICE_MERGE",
        "ASTRAL_CLOUD_SYNC_CHOICE_MERGE_DESC",
        "ArrowsUpDownIcon",
    ),
    (
        "push",
        "ASTRAL_CLOUD_SYNC_CHOICE_PUSH",
        "ASTRAL_CLOUD_SYNC_CHOICE_PUSH_DESC",
        "UploadIcon",
    ),
];

struct Status {
    signed_in: bool,
    enabled: bool,
    choosing: bool,
    syncing: bool,
    last_error: String,
    last_synced: String,
    missing: usize,
}

#[optimize(size)]
fn status() -> Status {
    let signed_in = account::current().is_some();
    let last_synced = cloud::last_synced_ms();

    Status {
        signed_in,
        enabled: cloud::wants_sync(),
        choosing: signed_in && cloud::needs_first_sync_choice(),
        syncing: cloud::is_syncing(),
        last_error: cloud::last_error(),
        last_synced: if last_synced == 0 {
            String::new()
        } else {
            local_time((last_synced / 1000) as i64)
        },
        missing: cloud::summary()
            .values()
            .map(|kind| kind.missing.len())
            .sum(),
    }
}

#[optimize(size)]
fn synced_text(status: &Status) -> String {
    if status.last_synced.is_empty() {
        tr("ASTRAL_CLOUD_SYNC_NEVER_SYNCED").to_owned()
    } else {
        tr_with(
            "ASTRAL_CLOUD_SYNC_LAST_SYNCED",
            &[("date", status.last_synced.clone())],
        )
    }
}

#[optimize(size)]
fn hero(status: &Status) -> (String, String, &'static str) {
    let (title, subtitle, icon): (String, String, &str) = if !status.signed_in {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_SIGNED_OUT").into(),
            tr("ASTRAL_CLOUD_SYNC_SIGN_IN_DESC").into(),
            "CloudIcon",
        )
    } else if status.syncing {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_SYNCING").into(),
            synced_text(status),
            "RetryIcon",
        )
    } else if status.choosing {
        (
            tr("ASTRAL_CLOUD_SYNC_CHOICE").into(),
            tr("ASTRAL_CLOUD_SYNC_CHOICE_DESC").into(),
            "CloudDownloadIcon",
        )
    } else if !status.enabled {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_OFF").into(),
            tr(if cloud::was_deleted_elsewhere() {
                "ASTRAL_CLOUD_SYNC_DELETED_ELSEWHERE"
            } else {
                "ASTRAL_CLOUD_SYNC_SIGN_IN_DESC"
            })
            .into(),
            "CloudIcon",
        )
    } else if !status.last_error.is_empty() {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_FAILED").into(),
            status.last_error.clone(),
            "WarningIcon",
        )
    } else if status.missing > 0 {
        (
            tr_with(
                "ASTRAL_CLOUD_SYNC_STATUS_MISSING",
                &[("count", status.missing.to_string())],
            ),
            synced_text(status),
            "WarningIcon",
        )
    } else if !status.last_synced.is_empty() {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_SYNCED").into(),
            synced_text(status),
            "CircleCheckIcon",
        )
    } else {
        (
            tr("ASTRAL_CLOUD_SYNC_STATUS_ON").into(),
            synced_text(status),
            "CloudIcon",
        )
    };

    (title, subtitle, icon)
}

#[optimize(size)]
fn hero_rows(status: &Status) -> Vec<Row> {
    let (title, subtitle, icon) = hero(status);
    let mut rows =
        vec![row("cloud-status", &title, &mana_asset(icon), ROW_INFO).subtitle(subtitle)];

    if !status.signed_in {
        rows.push(row(
            "cloud-sign-in",
            tr("ASTRAL_CLOUD_SIGN_IN"),
            &mana_asset("ClydeIcon"),
            ROW_ACTION,
        ));
    } else if !status.choosing && !status.syncing {
        rows.push(if status.enabled {
            row(
                "cloud-now",
                tr("ASTRAL_CLOUD_SYNC_NOW"),
                &mana_asset("RetryIcon"),
                ROW_ACTION,
            )
        } else {
            row(
                "cloud-turn-on",
                tr("ASTRAL_CLOUD_SYNC_TURN_ON"),
                &mana_asset("CloudIcon"),
                ROW_ACTION,
            )
        });
    }

    rows
}

#[optimize(size)]
fn list_ids(ids: &[String]) -> String {
    let listed = ids
        .iter()
        .take(LISTED_IDS)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");

    match ids.len().saturating_sub(LISTED_IDS) {
        0 => listed,
        rest => format!("{listed} +{rest}"),
    }
}

#[optimize(size)]
pub fn describe_kind(summary: &KindSummary) -> String {
    let mut parts = Vec::new();

    if !summary.missing.is_empty() {
        parts.push(tr_with(
            "ASTRAL_CLOUD_SYNC_MISSING",
            &[("names", list_ids(&summary.missing))],
        ));
    }

    if !summary.unsynced.is_empty() {
        parts.push(tr_with(
            "ASTRAL_CLOUD_SYNC_UNSYNCED",
            &[("names", list_ids(&summary.unsynced))],
        ));
    }

    if parts.is_empty() {
        tr("ASTRAL_CLOUD_SYNC_IN_SYNC").to_owned()
    } else {
        parts.join("\n")
    }
}

#[optimize(size)]
fn cloud_rows() -> Vec<Row> {
    let summary = cloud::summary();

    if summary.is_empty() {
        return Vec::new();
    }

    let mut rows: Vec<Row> = KIND_ROWS
        .iter()
        .filter_map(|(kind, label, icon)| {
            let kind_summary = summary.get(*kind)?;
            Some(
                row(
                    &format!("cloud-kind.{kind}"),
                    tr(label),
                    &mana_asset(icon),
                    ROW_INFO,
                )
                .subtitle(describe_kind(kind_summary))
                .detail(kind_summary.cloud.to_string()),
            )
        })
        .collect();
    let skipped = cloud::settings_skipped();

    if !skipped.is_empty() {
        rows.push(
            row(
                "cloud-settings-skipped",
                tr("ASTRAL_CLOUD_SYNC_SETTINGS_SKIPPED"),
                &mana_asset("WarningIcon"),
                ROW_INFO,
            )
            .subtitle(tr_with(
                "ASTRAL_CLOUD_SYNC_SETTINGS_SKIPPED_DESC",
                &[("names", list_ids(&skipped))],
            )),
        );
    }

    let saved = cloud::cloud_updated_at();

    if !saved.is_empty() {
        rows.push(
            row(
                "cloud-saved",
                tr("ASTRAL_CLOUD_SYNC_CLOUD_SAVED"),
                &mana_asset("ClockIcon"),
                ROW_INFO,
            )
            .detail(saved.replace('T', " ").chars().take(16).collect::<String>()),
        );
    }

    rows
}

#[optimize(size)]
fn storage_rows() -> Vec<Row> {
    let turned_off = cloud::storage_turned_off();
    let skipped = cloud::storage_skipped();
    let mut rows: Vec<Row> = crate::lua::host::synced_storage()
        .into_iter()
        .map(|plugin| {
            let on = !turned_off.contains(&plugin.identifier);

            let subtitle = if on && skipped.contains(&plugin.identifier) {
                tr("ASTRAL_CLOUD_SYNC_STORAGE_TOO_LARGE").to_owned()
            } else {
                plugin.keys.join(", ").replace('_', " ")
            };

            row(
                &format!("{STORAGE_ROW}{}", plugin.identifier),
                &plugin.name,
                &mana_asset("PuzzlePieceIcon"),
                ROW_SWITCH,
            )
            .subtitle(subtitle)
            .on(on)
        })
        .collect();

    if !rows.is_empty() {
        rows.push(row(
            "cloud-storage-note",
            tr("ASTRAL_CLOUD_SYNC_STORAGE_NOTE"),
            &mana_asset("CircleInformationIcon"),
            ROW_INFO,
        ));
    }

    rows
}

#[optimize(size)]
fn mode_rows() -> Vec<Row> {
    let current = cloud::mode();
    MODES
        .iter()
        .map(|(mode, label, description, icon)| {
            row(
                &format!("cloud-mode.{}", mode.name()),
                tr(label),
                &mana_asset(icon),
                if *mode == current {
                    ROW_SELECTED
                } else {
                    ROW_CHOICE
                },
            )
            .subtitle(tr(description))
        })
        .collect()
}

#[optimize(size)]
fn account_rows() -> Vec<Row> {
    let Some(signed_in) = account::current() else {
        return Vec::new();
    };

    let icon = if signed_in.image.starts_with("https://") {
        signed_in.image.clone()
    } else {
        mana_asset("UserIcon")
    };

    let mut rows = vec![
        row("cloud-account", &signed_in.name, &icon, ROW_INFO)
            .subtitle(tr("ASTRAL_CLOUD_DISCORD_ACCOUNT")),
        row(
            "cloud-hours",
            tr("ASTRAL_CLOUD_COUNT_HOURS"),
            &mana_asset("ClockIcon"),
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_CLOUD_COUNT_HOURS_DESC"))
        .on(cloud::counts_hours()),
        super::sync_devices_page::open_row(),
        super::stored_data_page::open_row(),
        row(
            "cloud-sign-out",
            tr("ASTRAL_CLOUD_SIGN_OUT"),
            &mana_asset("DoorExitIcon"),
            ROW_ACTION,
        ),
        row(
            "cloud-delete",
            tr("ASTRAL_CLOUD_SYNC_DELETE"),
            "res://ic_mana_trash",
            ROW_DANGER,
        ),
    ];

    if let Some(rank) = rank_row() {
        rows.insert(1, rank);
    }

    rows
}

fn rank_row() -> Option<Row> {
    let line = crate::app::usage_hours::rank_line()?;
    let hours = line.hours.to_string();
    let title = line
        .rank
        .unwrap_or_else(|| tr("ASTRAL_RANK_NONE").to_owned());

    let subtitle = match line.next {
        Some((next, needed)) => tr_with(
            "ASTRAL_RANK_PROGRESS",
            &[
                ("hours", hours),
                ("left", needed.saturating_sub(line.hours).to_string()),
                ("next", next),
            ],
        ),
        None => tr_with("ASTRAL_RANK_TOP", &[("hours", hours)]),
    };

    Some(row("cloud-rank", &title, "res://ic_mana_crown", ROW_INFO).subtitle(&subtitle))
}

#[optimize(size)]
fn choice_rows(busy: bool) -> Vec<Row> {
    if busy {
        return Vec::new();
    }

    FIRST_SYNC_CHOICES
        .iter()
        .map(|(value, label, description, icon)| {
            row(
                &format!("cloud-choice.{value}"),
                tr(label),
                &mana_asset(icon),
                ROW_LINK,
            )
            .subtitle(tr(description))
        })
        .collect()
}

#[optimize(size)]
pub fn model() -> Page {
    let status = status();
    let title = tr("ASTRAL_CLOUD_SYNC");

    if !status.signed_in {
        return page(title, vec![section("", hero_rows(&status))]);
    }

    if status.choosing {
        return page(
            title,
            vec![
                section("", hero_rows(&status)),
                section("", choice_rows(status.syncing)),
                section(tr("ASTRAL_CLOUD_ACCOUNT"), account_rows()),
            ],
        );
    }

    if cloud::lock::needs_key() {
        return page(
            title,
            vec![
                section("", sync_lock::locked_rows()),
                section(tr("ASTRAL_CLOUD_ACCOUNT"), account_rows()),
            ],
        );
    }

    let automatic = row(
        "cloud-enabled",
        tr("ASTRAL_CLOUD_SYNC_ENABLED"),
        &mana_asset("CloudIcon"),
        ROW_SWITCH,
    )
    .on(status.enabled);

    let manual = if status.enabled && !status.syncing {
        vec![
            row(
                "cloud-upload",
                tr("ASTRAL_CLOUD_SYNC_UPLOAD"),
                &mana_asset("UploadIcon"),
                ROW_LINK,
            ),
            row(
                "cloud-download",
                tr("ASTRAL_CLOUD_SYNC_DOWNLOAD"),
                &mana_asset("CloudDownloadIcon"),
                ROW_LINK,
            ),
            super::sync_copies_page::open_row(),
        ]
    } else {
        Vec::new()
    };

    page(
        title,
        vec![
            section("", hero_rows(&status)),
            section("", vec![automatic]),
            section(tr("ASTRAL_CLOUD_SYNC_IN_CLOUD"), cloud_rows()),
            section(tr("ASTRAL_CLOUD_SYNC_STORAGE"), storage_rows()),
            section(tr("ASTRAL_CLOUD_SYNC_MODE"), mode_rows()),
            section(tr("ASTRAL_CLOUD_SYNC_MANUAL"), manual),
            section(tr("ASTRAL_SYNC_LOCK_SECTION"), lock_rows(&status)),
            section(tr("ASTRAL_CLOUD_ACCOUNT"), account_rows()),
        ],
    )
}

fn lock_rows(status: &Status) -> Vec<Row> {
    let shown = status.enabled || cloud::lock::was_unlocked_elsewhere();

    if shown && !status.syncing {
        sync_lock::rows()
    } else {
        Vec::new()
    }
}

#[optimize(size)]
pub fn general_row() -> Row {
    let detail = if account::current().is_none() {
        tr("ASTRAL_CLOUD_SYNC_SIGNED_OUT")
    } else if cloud::wants_sync() {
        tr("ASTRAL_CLOUD_SYNC_ON")
    } else {
        tr("ASTRAL_CLOUD_SYNC_OFF")
    };

    row(
        ROUTE,
        tr("ASTRAL_CLOUD_SYNC"),
        &mana_asset("CloudIcon"),
        ROW_LINK,
    )
    .subtitle(tr("ASTRAL_CLOUD_SYNC_SUBTITLE"))
    .detail(detail)
}

#[optimize(size)]
fn confirm(pending: Pending, title: &str, message: &str, action: &str, destructive: bool) {
    let question = Question {
        title: title.into(),
        message: message.into(),
        confirm: action.into(),
        cancel: tr("ASTRAL_LINK_CANCEL").into(),
        destructive,
        ..Question::default()
    };

    cloud::ask(pending, &question);
}

#[optimize(size)]
pub fn action(key: &str) -> Option<String> {
    if sync_lock::action(key) {
        crate::app::refresh_settings();
        return None;
    }

    match key {
        super::sync_devices_page::ROUTE => {
            cloud::sessions::forget();
            return Some(super::sync_devices_page::ROUTE.to_owned());
        }
        super::sync_copies_page::ROUTE => {
            cloud::copies::forget();
            return Some(super::sync_copies_page::ROUTE.to_owned());
        }
        super::stored_data_page::ROUTE => {
            cloud::stored_data::forget();
            return Some(super::stored_data_page::ROUTE.to_owned());
        }
        "switch.cloud-hours" => {
            cloud::set_counts_hours(!cloud::counts_hours());
            crate::app::usage_hours::forget_uncounted();
        }
        "cloud-sign-in" => account::sign_in(),
        "cloud-sign-out" => account::sign_out(),
        "cloud-now" => cloud::now_in_background(None),
        "cloud-turn-on" => cloud::set_enabled(true),
        "switch.cloud-enabled" => cloud::set_enabled(!cloud::wants_sync()),
        "cloud-upload" => confirm(
            Pending::Upload,
            tr("ASTRAL_CLOUD_SYNC_UPLOAD"),
            tr("ASTRAL_CLOUD_SYNC_CHOICE_PUSH_CONFIRM"),
            tr("ASTRAL_CLOUD_SYNC_REPLACE"),
            true,
        ),
        "cloud-download" => confirm(
            Pending::Download,
            tr("ASTRAL_CLOUD_SYNC_DOWNLOAD"),
            tr("ASTRAL_CLOUD_SYNC_CHOICE_PULL_CONFIRM"),
            tr("ASTRAL_CLOUD_SYNC_REPLACE"),
            true,
        ),
        "cloud-delete" => confirm(
            Pending::Delete,
            tr("ASTRAL_CLOUD_SYNC_DELETE"),
            tr("ASTRAL_CLOUD_SYNC_DELETE_CONFIRM"),
            tr("ASTRAL_CLOUD_SYNC_DELETE_ACTION"),
            true,
        ),
        "cloud-choice.pull" => cloud::resolve_first_sync(Strategy::Pull),
        "cloud-choice.merge" => cloud::resolve_first_sync(Strategy::Merge),
        "cloud-choice.push" => confirm(
            Pending::FirstPush,
            tr("ASTRAL_CLOUD_SYNC_CHOICE_PUSH"),
            tr("ASTRAL_CLOUD_SYNC_CHOICE_PUSH_CONFIRM"),
            tr("ASTRAL_CLOUD_SYNC_REPLACE"),
            true,
        ),
        _ => {
            if let Some(mode) = key.strip_prefix("cloud-mode.").and_then(Mode::parse) {
                cloud::set_mode(mode);
            } else if let Some(plugin) = key
                .strip_prefix("switch.")
                .and_then(|key| key.strip_prefix(STORAGE_ROW))
            {
                cloud::toggle_storage(plugin);
            }
        }
    }

    crate::app::refresh_settings();
    None
}
