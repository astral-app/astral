use std::sync::Arc;

use serde_json::{Value, json};

use super::{
    host, host_list, plugin_with_id, plugins, setup_share::LISTED_KINDS, store_setting, string,
    uninstall_plugin,
};

use crate::plugins::listing_texts;
use crate::plugins::repositories::{self, Repository};
use crate::plugins::signers;
use crate::support::translations::{tr, tr_with};

const SHEET: u64 = crate::app::star_prompt::SHEET - 6;
const KEEP: &str = "keep";
const UNINSTALL: &str = "uninstall";

/// Installed plugins that stop running once this repository is gone.
fn dependent_plugins(remaining: &[Repository], key: &str) -> Vec<Value> {
    if remaining.iter().any(|repository| repository.key == key) {
        return Vec::new();
    }

    plugins()
        .into_iter()
        .filter(|plugin| signers::signer(&string(plugin, "id")).as_deref() == Some(key))
        .collect()
}

struct Look {
    folder: String,
    identifier: String,
    name: String,
}

/// Installed themes, packs and bundles that came from this repository and can still load from it.
fn dependent_looks(remaining: &[Repository], key: &str) -> Vec<Look> {
    if remaining.iter().any(|repository| repository.key == key) {
        return Vec::new();
    }

    LISTED_KINDS
        .iter()
        .flat_map(|(kind, listed)| {
            host_list(listed)
                .into_iter()
                .filter(crate::app::addon_removal::removable)
                .map(move |entry| Look {
                    folder: format!("{kind}s"),
                    identifier: string(&entry, "id"),
                    name: listing_texts::name(&entry),
                })
        })
        .filter(|look| {
            let addon = signers::addon_name(&look.folder, &look.identifier);
            signers::signer(&addon).as_deref() == Some(key)
        })
        .collect()
}

pub fn spec(repository: &Repository, plugins: &[String], looks: &[String]) -> Value {
    let mut items = vec![json!({
        "type": "text",
        "text": tr("ASTRAL_REPOSITORY_REMOVE_MESSAGE"),
        "align": "center",
    })];
    let mut buttons = Vec::new();

    if plugins.is_empty() && looks.is_empty() {
        buttons.push(json!({"label": tr("ASTRAL_REMOVE"), "action": KEEP, "style": "danger"}));
    } else {
        items.extend(
            [
                ("ASTRAL_REPOSITORY_REMOVE_PLUGINS", plugins),
                ("ASTRAL_REPOSITORY_REMOVE_LOOKS", looks),
            ]
            .into_iter()
            .filter(|(_, names)| !names.is_empty())
            .map(|(text, names)| {
                json!({
                    "type": "text",
                    "text": tr_with(text, &[("names", names.join(", "))]),
                    "color": "danger",
                    "align": "center",
                })
            }),
        );

        let (with, keep) = if looks.is_empty() {
            (
                "ASTRAL_REPOSITORY_REMOVE_WITH_PLUGINS",
                "ASTRAL_REPOSITORY_REMOVE_KEEP",
            )
        } else {
            (
                "ASTRAL_REPOSITORY_REMOVE_WITH_ADDONS",
                "ASTRAL_REPOSITORY_REMOVE_KEEP_ADDONS",
            )
        };

        buttons.push(json!({
            "label": tr(with),
            "action": UNINSTALL,
            "style": "danger",
        }));
        buttons.push(json!({"label": tr(keep), "action": KEEP}));
    }

    json!({
        "compact": true,
        "title": tr_with("ASTRAL_REPOSITORY_REMOVE_TITLE", &[("name", repository.name.clone())]),
        "subtitle": repository.url,
        "items": items,
        "footer": [{ "type": "buttons", "direction": "column", "buttons": buttons }],
    })
}

fn remove(repository: &Repository, uninstall: bool) {
    let remaining = repositories::removed(repositories::trusted(), &repository.url);

    if uninstall {
        for plugin in dependent_plugins(&remaining, &repository.key) {
            let identifier = string(&plugin, "id");

            if let Some(plugin) = plugin_with_id(&identifier) {
                uninstall_plugin(&identifier, &plugin);
            }
        }

        for look in dependent_looks(&remaining, &repository.key) {
            host("uninstallAddon", &json!([look.folder, look.identifier]));
        }
    }

    store_setting(repositories::SETTING, repositories::encode(&remaining));
    crate::plugins::marketplace::refresh_catalog();
    crate::app::refresh_settings();
}

pub fn ask(url: &str) {
    let trusted = repositories::trusted();

    let Some(repository) = trusted
        .iter()
        .find(|repository| repository.url == url)
        .cloned()
    else {
        return;
    };

    let remaining = repositories::removed(trusted, url);
    let affected: Vec<String> = dependent_plugins(&remaining, &repository.key)
        .iter()
        .map(|plugin| listing_texts::name(plugin))
        .collect();
    let looks: Vec<String> = dependent_looks(&remaining, &repository.key)
        .into_iter()
        .map(|look| look.name)
        .collect();
    let spec = spec(&repository, &affected, &looks);
    let events: crate::app::phoenix_sheets::EventHandler =
        Arc::new(move |action: &str, _: &str, ended: bool| {
            if ended || ![KEEP, UNINSTALL].contains(&action) {
                return;
            }

            let (repository, uninstall) = (repository.clone(), action == UNINSTALL);
            crate::app::phoenix_sheets::close(SHEET);
            crate::support::executor::spawn(move || remove(&repository, uninstall));
        });
    crate::app::phoenix_sheets::open(SHEET, &spec, events);
}
