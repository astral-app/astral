use serde_json::{Value, json};

use crate::host::platform_call::Call;
use crate::support::translations::{tr, tr_with};

use super::{Platform, Plugin, platform, with_store};

const KEPT: &str = "astral::secrets.kept";
const LOST: &str = "astral::secrets.lost";
const PROBE: &str = "astral::secrets.probe";

fn names(section: &str, plugin: &str) -> Vec<String> {
    with_store(None, |store| store.get(section, plugin))
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn write(section: &str, plugin: &str, names: &[String]) {
    with_store((), |store| {
        if names.is_empty() {
            store.remove(section, plugin);
        } else {
            store.set(section, plugin, json!(names));
        }
    });
    super::save_store_soon();
}

fn listed(section: &str, plugin: &str, key: &str) -> bool {
    names(section, plugin).iter().any(|name| name == key)
}

fn list(section: &str, plugin: &str, key: &str) {
    let mut names = names(section, plugin);

    if !names.iter().any(|name| name == key) {
        names.push(key.to_owned());
        write(section, plugin, &names);
    }
}

fn unlist(section: &str, plugin: &str, key: &str) {
    let mut names = names(section, plugin);
    let before = names.len();
    names.retain(|name| name != key);

    if names.len() != before {
        write(section, plugin, &names);
    }
}

/// Remembers that this device holds a plugin's secret, by name only.
pub fn found(plugin: &str, key: &str) {
    list(KEPT, plugin, key);
    unlist(LOST, plugin, key);
}

pub fn removed(plugin: &str, key: &str) {
    unlist(KEPT, plugin, key);
    unlist(LOST, plugin, key);
}

/// Whether secrets can be stored right now, so a locked store isn't taken for an empty one.
fn store_answers() -> bool {
    matches!(
        platform(Call::WriteSecret {
            name: PROBE,
            value: "1"
        }),
        Platform::Value(Value::Bool(true))
    )
}

/// A secret this plugin once stored is gone, as after restoring a phone backup, which leaves secrets out.
pub fn missing(plugin: &Plugin, key: &str) {
    let identifier = plugin.identifier();

    if !listed(KEPT, identifier, key) || !store_answers() {
        return;
    }

    let first = !is_lost(identifier);
    list(LOST, identifier, key);
    unlist(KEPT, identifier, key);

    if first {
        platform(Call::ShowToast {
            toast: 0,
            spec: &json!({
                "title": tr_with("ASTRAL_ADDON_LOST_SECRETS_TITLE", &[("plugin", plugin.package.name.clone())]),
                "content": tr("ASTRAL_ADDON_LOST_SECRETS"),
            }),
        });
    }
}

pub fn is_lost(plugin: &str) -> bool {
    !names(LOST, plugin).is_empty()
}

pub fn forget(plugin: &str) {
    write(KEPT, plugin, &[]);
    write(LOST, plugin, &[]);
}
