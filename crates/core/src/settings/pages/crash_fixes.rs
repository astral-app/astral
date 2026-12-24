use serde_json::Value;

use super::{
    Changed, blamed_plugin, catalog_package, compatible, host_list, install_from_key,
    latest_astral_version, plugins, sideload, string, version,
};

use crate::diagnostics::reports::{happened_with_fix, has_fix};
use crate::support::translations::{tr, tr_with};

pub(super) const UPDATE: &str = "crash-update.";

/// What a report knows about its fix, compared with what is installed and what can be installed.
#[derive(Debug, PartialEq, Eq)]
pub struct Known {
    pub status: String,
    pub update: Option<String>,
}

/// The versions a fix is compared with: the installed one, and the newest one there is to install.
pub struct Versions {
    pub installed: String,
    pub newest: String,
}

/// Reads the recorded fix of a report. A crash that happened on a version with the fix shows none.
#[optimize(size)]
pub fn known(
    report: &Value,
    name: &str,
    versions: impl FnOnce(Option<&str>) -> Versions,
) -> Option<Known> {
    let fix = report.get("fixed")?;

    if happened_with_fix(&report["environment"], fix) {
        return None;
    }

    let addon = fix.get("addon").and_then(Value::as_str);
    let versions = versions(addon);
    let fixed_in = [
        ("name", name.to_owned()),
        ("version", string(fix, "version")),
    ];

    if has_fix(&versions.installed, fix) {
        return Some(Known {
            status: tr_with("ASTRAL_CRASH_FIXED_INSTALLED", &fixed_in),
            update: None,
        });
    }

    Some(Known {
        status: tr_with("ASTRAL_CRASH_FIXED", &fixed_in),
        update: has_fix(&versions.newest, fix).then(|| tr("ASTRAL_UPDATE").to_owned()),
    })
}

#[optimize(size)]
fn versions(addon: Option<&str>, installed: &[Value]) -> Versions {
    let Some(addon) = addon else {
        return Versions {
            installed: version(),
            newest: latest_astral_version(),
        };
    };

    Versions {
        installed: installed
            .iter()
            .find(|plugin| string(plugin, "id") == addon)
            .map(|plugin| string(plugin, "version"))
            .unwrap_or_default(),
        newest: catalog_package("plugin", addon)
            .and_then(compatible)
            .map(|package| string(&package, "version"))
            .unwrap_or_default(),
    }
}

#[optimize(size)]
fn fixed_name(report: &Value, installed: &[Value]) -> String {
    let Some(addon) = report["fixed"].get("addon").and_then(Value::as_str) else {
        return "astral".to_owned();
    };

    blamed_plugin(report, installed)
        .filter(|plugin| string(plugin, "id") == addon)
        .map_or_else(|| addon.to_owned(), |plugin| string(&plugin, "name"))
}

#[optimize(size)]
pub(super) fn of(report: &Value, installed: &[Value]) -> Option<Known> {
    known(report, &fixed_name(report, installed), |addon| {
        versions(addon, installed)
    })
}

#[optimize(size)]
pub(super) fn update(index: usize, changed: &Changed) {
    let reports = host_list("crashReports");

    let Some(report) = reports
        .get(index)
        .filter(|report| of(report, &plugins()).is_some_and(|known| known.update.is_some()))
    else {
        return;
    };

    match report["fixed"].get("addon").and_then(Value::as_str) {
        Some(addon) => install_from_key(&format!("plugin.{addon}"), changed),
        None => sideload::update_astral(),
    }
}
