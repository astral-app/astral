//! What takes up space on the phone: every addon with its data, downloaded pictures and older versions.

use serde_json::Value;

use super::{
    ROW_ACTION, ROW_INFO, ROW_LINK, host_list, mana_asset, page, plugin_with_id, plugins, row,
    section, size_text,
};

use crate::app::disk_use::{Owner, Use, measure};
use crate::app::state::app;
use crate::lua::host::api::storage;
use crate::plugins::listing_texts;
use crate::settings::model::{Page, Row};
use crate::support::image_cache;
use crate::support::translations::tr;

pub const ROUTE: &str = "space";
const CLEAR: &str = "space-clear-pictures";
const ASTRAL: &str = "astral";
const ADDON: &str = "space-addon.";

pub(super) fn link_row() -> Row {
    row(
        ROUTE,
        tr("ASTRAL_STORAGE"),
        "res://ic_mana_folder",
        ROW_LINK,
    )
}

fn measured() -> Use {
    let Some(current) = app() else {
        return Use::default();
    };

    let mut used = measure(std::path::Path::new(&current.state));
    let storage = storage();

    for plugin in plugins() {
        let identifier = super::string(&plugin, "id");
        used.credit(&identifier, storage.used(&identifier) as u64);
    }

    used
}

fn themes() -> Vec<Value> {
    host_list("themes")
}

fn addon_row(identifier: &str, themes: &[Value]) -> Row {
    if let Some(plugin) = plugin_with_id(identifier) {
        return row(
            &format!("{ADDON}{identifier}"),
            &listing_texts::name(&plugin),
            "res://ic_mana_puzzle_piece",
            ROW_LINK,
        );
    }

    let theme = themes.iter().find(|theme| theme["id"] == identifier);
    let name = theme.map_or_else(|| identifier.to_owned(), listing_texts::name);

    row(&format!("space.{identifier}"), &name, "", ROW_INFO)
}

fn owner_row(owner: &Owner, themes: &[Value]) -> Row {
    let known = |key: &str, title: &str, icon: &str| row(key, title, icon, ROW_INFO);

    match owner {
        Owner::Addon(identifier) => addon_row(identifier, themes),
        Owner::Pictures => known(
            "space.pictures",
            tr("ASTRAL_STORAGE_PICTURES"),
            &mana_asset("ImageIcon"),
        ),
        Owner::OlderVersions => known(
            "space.older",
            tr("ASTRAL_STORAGE_OLDER"),
            "res://ic_mana_retry",
        ),
        Owner::Astral => known("space.astral", ASTRAL, "res://ic_mana_settings"),
    }
}

#[optimize(size)]
pub fn model() -> Page {
    let used = measured();
    let themes = themes();
    let rows = used
        .biggest_first()
        .iter()
        .map(|(owner, bytes)| owner_row(owner, &themes).detail(size_text(*bytes)))
        .collect();
    let clear = row(
        CLEAR,
        tr("ASTRAL_STORAGE_CLEAR_PICTURES"),
        "res://ic_mana_trash",
        ROW_ACTION,
    )
    .subtitle(tr("ASTRAL_STORAGE_CLEAR_PICTURES_DESC"));

    page(
        tr("ASTRAL_STORAGE"),
        vec![
            section(&size_text(used.total), rows),
            section("", vec![clear]),
        ],
    )
}

pub fn action(key: &str) -> Option<String> {
    if key == CLEAR {
        image_cache::clear();
        crate::app::refresh_settings();
        return None;
    }

    key.strip_prefix(ADDON)
        .map(|identifier| format!("{}{identifier}", super::PLUGIN_ROUTE))
}
