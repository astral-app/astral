use std::sync::Arc;

use serde_json::{Value, json};

use super::{plugin_with_id, plugins, store_setting, string, uninstall_plugin};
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

pub fn spec(repository: &Repository, affected: &[String]) -> Value {
    let mut items = vec![json!({
        "type": "text",
        "text": tr("ASTRAL_REPOSITORY_REMOVE_MESSAGE"),
        "align": "center",
    })];
    let mut buttons = Vec::new();

    if affected.is_empty() {
        buttons.push(json!({"label": tr("ASTRAL_REMOVE"), "action": KEEP, "style": "danger"}));
    } else {
        items.push(json!({
            "type": "text",
            "text": tr_with("ASTRAL_REPOSITORY_REMOVE_PLUGINS", &[("names", affected.join(", "))]),
            "color": "danger",
            "align": "center",
        }));
        buttons.push(json!({
            "label": tr("ASTRAL_REPOSITORY_REMOVE_WITH_PLUGINS"),
            "action": UNINSTALL,
            "style": "danger",
        }));
        buttons.push(json!({"label": tr("ASTRAL_REPOSITORY_REMOVE_KEEP"), "action": KEEP}));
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
        .map(|plugin| string(plugin, "name"))
        .collect();
    let spec = spec(&repository, &affected);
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
