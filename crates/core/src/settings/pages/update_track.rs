use std::sync::OnceLock;

use serde_json::json;

use super::{ROW_SWITCH, flag, row, store_setting, string, version_is_newer, with_settings};
use crate::settings::model::Row;
use crate::support::translations::tr;

pub(super) const SETTING: &str = "daily-updates";
const SOURCE_READERS: [&str; 3] = ["altstore", "sidestore", "feather"];

struct Install {
    sideloaded: bool,
    reads_source: bool,
}

#[optimize(size)]
fn install() -> &'static Install {
    static INSTALL: OnceLock<Install> = OnceLock::new();

    INSTALL.get_or_init(|| {
        let install = crate::app::reports::install();
        let signing = string(&install, "install").to_lowercase();
        let sideloaded = !flag(&install, "android")
            && !flag(&install, "liveContainer")
            && string(&install, "jailbreak").is_empty();

        Install {
            sideloaded,
            reads_source: sideloaded && SOURCE_READERS.iter().any(|app| signing.contains(app)),
        }
    })
}

#[optimize(size)]
fn follows_daily() -> bool {
    let install = install();

    install.sideloaded
        && with_settings(install.reads_source, |settings| {
            settings.get_boolean("astral", SETTING, install.reads_source)
        })
}

#[optimize(size)]
pub(super) fn toggle() {
    store_setting(SETTING, json!(!follows_daily()));
}

#[optimize(size)]
pub fn daily_version(released: &str, daily: &str) -> String {
    if daily.is_empty() || version_is_newer(daily, released) {
        released.to_owned()
    } else {
        daily.to_owned()
    }
}

#[optimize(size)]
pub(super) fn offered(released: String, daily: &str) -> String {
    if follows_daily() {
        daily_version(&released, daily)
    } else {
        released
    }
}

#[optimize(size)]
pub(super) fn rows() -> Vec<Row> {
    if !install().sideloaded {
        return Vec::new();
    }

    vec![
        row(
            SETTING,
            tr("ASTRAL_DAILY_UPDATES"),
            "res://ic_mana_clock",
            ROW_SWITCH,
        )
        .subtitle(tr("ASTRAL_DAILY_UPDATES_SUBTITLE"))
        .on(follows_daily()),
        super::earlier_versions::link_row(),
    ]
}
