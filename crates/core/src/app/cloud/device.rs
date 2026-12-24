use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::merge::{Action, Bucket, Document, Install, KINDS, KindDocument};
use super::storage_merge::LocalStores;
use super::theme_merge::LocalThemes;
use crate::app::own_themes;
use crate::settings::pages::{self as settings, InstallOutcome};

use crate::plugins::bundles::is_part;

use astral_sync_format::{
    BUNDLES, CORE_BUCKET, LOCAL_BUCKET_PREFIX, applied_parts, stays_on_device, used_parts,
};

pub const PLUGIN_BUCKET: &str = "plugins";
pub const DEFAULT_APPLIED: &str = "discord";

const INSTALL_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct KindSummary {
    pub cloud: usize,
    pub missing: Vec<String>,
    pub unsynced: Vec<String>,
}

pub fn is_local_key(store: &str, key: &str) -> bool {
    store.starts_with(LOCAL_BUCKET_PREFIX) || (store == CORE_BUCKET && stays_on_device(key))
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn singular(kind: &str) -> &str {
    kind.strip_suffix('s').unwrap_or(kind)
}

fn listed_method(kind: &str) -> &'static str {
    match kind {
        "themes" => "themes",
        "icon-packs" => "iconPacks",
        "emoji-packs" => "emojiPacks",
        "font-packs" => "fontPacks",
        "sound-packs" => "soundPacks",
        BUNDLES => "bundles",
        _ => "plugins",
    }
}

fn active_method(kind: &str) -> Option<&'static str> {
    match kind {
        "themes" => Some("activeTheme"),
        "icon-packs" => Some("activeIconPack"),
        "emoji-packs" => Some("activeEmojiPack"),
        "font-packs" => Some("activeFontPack"),
        "sound-packs" => Some("activeSoundPack"),
        _ => None,
    }
}

fn pack_kind(kind: &str) -> &'static str {
    match kind {
        "icon-packs" => "icon_pack",
        "emoji-packs" => "emoji_pack",
        "font-packs" => "font_pack",
        "sound-packs" => "sound_pack",
        _ => "",
    }
}

fn installed_entries(kind: &str) -> Vec<Value> {
    settings::host_list(listed_method(kind))
        .into_iter()
        .filter(|entry| {
            !flag(entry, "bundled")
                && !flag(entry, "internal")
                && !is_part(entry)
                && !text(entry, "id").is_empty()
        })
        .collect()
}

fn installed_ids(kind: &str) -> Vec<String> {
    installed_entries(kind)
        .iter()
        .map(|entry| text(entry, "id"))
        .collect()
}

fn is_installed(kind: &str, id: &str) -> bool {
    installed_ids(kind).iter().any(|installed| installed == id)
}

fn applied(kind: &str) -> Option<String> {
    active_method(kind)
        .map(settings::host_text)
        .filter(|id| !id.is_empty() && id != DEFAULT_APPLIED)
}

fn catalog_urls(catalog: &Value, kind: &str) -> BTreeMap<String, String> {
    catalog
        .get(kind)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|package| {
            Some((
                text(package, "id"),
                crate::plugins::marketplace::package_url(package)?,
            ))
        })
        .filter(|(id, _)| !id.is_empty())
        .collect()
}

fn synced_urls(kind: &str, synced: &[&Document]) -> BTreeMap<String, String> {
    synced
        .iter()
        .flat_map(|document| document.kind(kind).installs)
        .map(|install| (install.id, install.url))
        .collect()
}

/// Describes the installed addons of a kind. One the catalog lacks keeps the link it synced with.
pub fn describe_installed(
    kind: &str,
    installed: &[Value],
    current: Option<String>,
    catalog: &Value,
    synced: &[&Document],
) -> KindDocument {
    let mut sources = synced_urls(kind, synced);
    sources.extend(catalog_urls(catalog, kind));
    let installs: Vec<Install> = installed
        .iter()
        .filter_map(|entry| {
            let id = text(entry, "id");
            let url = sources.get(&id)?.clone();

            let enabled = if kind == "plugins" {
                flag(entry, "enabled")
            } else {
                current.as_deref() == Some(id.as_str())
            };

            Some(Install { id, url, enabled })
        })
        .collect();
    let known = current.filter(|id| installs.iter().any(|install| &install.id == id));

    KindDocument {
        installs,
        applied: known,
    }
}

/// Describes the bundles and which of their parts are in use, one of which can be without the others.
pub fn describe_bundles(
    installed: &[Value],
    used: BTreeMap<String, String>,
    catalog: &Value,
    synced: &[&Document],
) -> KindDocument {
    let mut described = describe_installed(BUNDLES, installed, None, catalog, synced);
    let known = used
        .into_iter()
        .filter(|(_, bundle)| described.installs.iter().any(|kept| &kept.id == bundle))
        .collect();
    described.applied = applied_parts(&known);

    described
}

fn used_bundles() -> BTreeMap<String, String> {
    crate::app::state::app()
        .map(crate::app::bundles::used)
        .unwrap_or_default()
}

fn plugin_settings(id: &str) -> Option<Bucket> {
    match super::local::get(PLUGIN_BUCKET, &format!("{id}.setting")) {
        Some(Value::Object(values)) if !values.is_empty() => Some(values),
        _ => None,
    }
}

pub fn core_settings(snapshot: &Value) -> Bucket {
    let mut core: Map<String, Value> = snapshot
        .get(CORE_BUCKET)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    core.retain(|key, _| !stays_on_device(key));
    core
}

pub fn collect(synced: &[&Document]) -> Document {
    let catalog = crate::plugins::marketplace::current_catalog();
    let addons: BTreeMap<String, KindDocument> = KINDS
        .iter()
        .map(|kind| {
            let installed = installed_entries(kind);

            let described = if *kind == BUNDLES {
                describe_bundles(&installed, used_bundles(), &catalog, synced)
            } else {
                describe_installed(kind, &installed, applied(kind), &catalog, synced)
            };

            ((*kind).to_owned(), described)
        })
        .collect();
    let mut buckets = BTreeMap::new();
    let core = core_settings(&super::local::snapshot());

    if !core.is_empty() {
        buckets.insert(CORE_BUCKET.to_owned(), core);
    }

    for install in addons
        .get("plugins")
        .map(|kind| kind.installs.as_slice())
        .unwrap_or_default()
    {
        if let Some(values) = plugin_settings(&install.id) {
            buckets.insert(install.id.clone(), values);
        }
    }

    Document {
        addons,
        settings: buckets,
        storage: None,
        themes: None,
    }
}

pub fn collect_themes(removed: BTreeSet<String>) -> LocalThemes {
    let themes = crate::app::state::app().map(own_themes::all);

    LocalThemes::new(themes.unwrap_or_default(), removed)
}

/// Names one of the user's own themes as the applied one, which the catalog knows nothing about.
pub fn name_own_theme(document: &mut Document, themes: &LocalThemes) {
    let kind = document.kind_mut("themes");

    if kind.applied.is_none() {
        kind.applied = applied("themes").filter(|id| themes.themes.contains_key(id));
    }
}

pub fn collect_storage(installs: &[Install]) -> LocalStores {
    let turned_off = super::storage_turned_off();
    let storage = crate::lua::host::api::storage();
    let stores = crate::lua::host::synced_storage()
        .into_iter()
        .filter(|plugin| !turned_off.contains(&plugin.identifier))
        .filter(|plugin| {
            installs
                .iter()
                .any(|install| install.id == plugin.identifier)
        })
        .map(|plugin| {
            let saved = plugin
                .keys
                .into_iter()
                .map(|key| {
                    let value = storage.get(&plugin.identifier, &key).unwrap_or(Value::Null);
                    (key, value)
                })
                .collect();

            (plugin.identifier, saved)
        })
        .collect();

    LocalStores {
        stores,
        removed: super::removed_storage(),
    }
}

fn own_theme_ids(document: &Document, kind: &str) -> Vec<String> {
    document
        .themes
        .iter()
        .filter(|_| kind == "themes")
        .flat_map(|themes| themes.keys().cloned())
        .collect()
}

pub fn summarize(document: &Document) -> BTreeMap<String, KindSummary> {
    KINDS
        .iter()
        .map(|kind| {
            let installed = installed_ids(kind);
            let ids: BTreeSet<String> = document
                .kind(kind)
                .installs
                .into_iter()
                .map(|install| install.id)
                .chain(own_theme_ids(document, kind))
                .collect();

            let summary = KindSummary {
                cloud: ids.len(),
                missing: ids
                    .iter()
                    .filter(|id| !installed.contains(id))
                    .cloned()
                    .collect(),
                unsynced: installed
                    .into_iter()
                    .filter(|id| !ids.contains(id))
                    .collect(),
            };

            ((*kind).to_owned(), summary)
        })
        .collect()
}

fn install_and_wait(package: &Value, kind: &str) -> InstallOutcome {
    let (sender, receiver) = std::sync::mpsc::channel();
    settings::install_package(
        package,
        singular(kind),
        Box::new(move |outcome| {
            let _ = sender.send(outcome);
        }),
    );

    receiver
        .recv_timeout(INSTALL_TIMEOUT)
        .unwrap_or_else(|_| InstallOutcome::Failed("it took too long".to_owned()))
}

fn install(kind: &str, install: &Install) -> bool {
    if is_installed(kind, &install.id) {
        return true;
    }

    let Some(package) = settings::catalog_package(singular(kind), &install.id) else {
        crate::app::host::log(&format!(
            "Failed to install the synced {kind} {}: not in the catalog",
            install.id
        ));
        return false;
    };

    if let InstallOutcome::Failed(reason) = install_and_wait(&package, kind) {
        crate::app::host::log(&format!(
            "Failed to install the synced {kind} {}: {reason}",
            install.id
        ));
        return false;
    }

    if kind == "plugins" {
        settings::set_enabled(&install.id, install.enabled);
    }

    true
}

fn delete(kind: &str, id: &str) -> bool {
    let Some(entry) = installed_entries(kind)
        .into_iter()
        .find(|entry| text(entry, "id") == id)
    else {
        return true;
    };

    match kind {
        "plugins" => settings::uninstall_plugin(id, &entry),
        BUNDLES => {
            settings::host("uninstallBundle", &json!([id]));
        }
        "themes" => {
            if let Some(current) = crate::app::state::app() {
                let _ = std::fs::remove_file(
                    std::path::Path::new(&current.state)
                        .join("themes")
                        .join(format!("{id}.toml")),
                );
            }
        }
        _ => {
            let directory = text(&entry, "directory");

            if !directory.is_empty() {
                let _ = std::fs::remove_dir_all(&directory);
            }

            if let Some(current) = crate::app::state::app() {
                current.invalidate_packs();
            }
        }
    }

    !is_installed(kind, id)
}

fn is_available(kind: &str, id: &str) -> bool {
    settings::host_list(listed_method(kind))
        .iter()
        .any(|entry| !is_part(entry) && text(entry, "id") == id)
}

fn follow_bundles(applied: Option<&str>) -> bool {
    crate::app::state::app()
        .is_some_and(|current| crate::app::bundles::follow(current, &used_parts(applied)))
}

fn apply_pack(kind: &str, id: Option<&str>) -> bool {
    if kind == BUNDLES {
        return follow_bundles(id);
    }

    if id.is_some_and(|id| !is_available(kind, id)) {
        return false;
    }

    let id = id.unwrap_or(DEFAULT_APPLIED);

    if kind == "themes" {
        return show_theme(id);
    }

    settings::select_pack(pack_kind(kind), id)
}

/// Shows a theme without making it the day or night one, which only the user's own pick does.
fn show_theme(id: &str) -> bool {
    let Some(current) = crate::app::state::app() else {
        return false;
    };

    crate::app::theme::apply(current, id);
    true
}

fn follow_theme_schedule() {
    if let Some(current) = crate::app::state::app() {
        crate::app::theme_schedule::follow(current);
    }
}

fn set_setting(store: &str, key: &str, value: Option<&Value>) -> bool {
    let (bucket, path) = if store == CORE_BUCKET {
        (CORE_BUCKET.to_owned(), key.to_owned())
    } else {
        (PLUGIN_BUCKET.to_owned(), format!("{store}.setting.{key}"))
    };

    if is_local_key(&bucket, &path) {
        return true;
    }

    super::local::put(&bucket, &path, value.cloned());
    true
}

fn set_storage(plugin: &str, key: &str, value: Option<&Value>) -> bool {
    let storage = crate::lua::host::api::storage();
    let outcome = storage.set(plugin, key, value.unwrap_or(&Value::Null));
    let saved = matches!(
        outcome,
        crate::plugins::storage::SAVED | crate::plugins::storage::REMOVED
    );

    if !saved {
        crate::app::host::log(&format!("Failed to save the synced data of {plugin}"));
    }

    saved
}

fn set_theme(id: &str, theme: Option<&Value>) -> bool {
    let saved =
        crate::app::state::app().is_some_and(|current| own_themes::receive(current, id, theme));

    if !saved {
        crate::app::host::log(&format!("Failed to save the synced theme {id}"));
    }

    saved
}

fn apply_one(action: &Action) -> bool {
    match action {
        Action::Install {
            kind,
            install: wanted,
        } => install(kind, wanted),
        Action::Delete { kind, id } => delete(kind, id),
        Action::SetEnabled { kind, id, enabled } => {
            if kind == "plugins" {
                settings::set_enabled(id, *enabled);
            }

            true
        }
        Action::Apply { kind, id } => kind == "plugins" || apply_pack(kind, id.as_deref()),
        Action::SetSetting { store, key, value } => set_setting(store, key, value.as_ref()),
        Action::SetStorage { plugin, key, value } => set_storage(plugin, key, value.as_ref()),
        Action::SetTheme { id, theme } => set_theme(id, theme.as_ref()),
    }
}

fn touched_plugins(actions: &[Action]) -> Vec<String> {
    let mut plugins: Vec<String> = actions
        .iter()
        .filter_map(|action| match action {
            Action::SetSetting { store, .. } if store != CORE_BUCKET => Some(store.clone()),
            Action::SetStorage { plugin, .. } => Some(plugin.clone()),
            _ => None,
        })
        .collect();
    plugins.sort();
    plugins.dedup();
    plugins.retain(|id| is_installed("plugins", id));
    plugins
}

fn installed_plugins(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Install { kind, install } if kind == "plugins" => Some(install.id.clone()),
            _ => None,
        })
        .collect()
}

/// Whether an action can be saved before the downloads, so a change made while they run is not written over.
fn stored_without(action: &Action, installing: &[String]) -> bool {
    match action {
        Action::SetSetting { store: addon, .. } | Action::SetStorage { plugin: addon, .. } => {
            !installing.contains(addon)
        }
        Action::SetTheme { .. } => true,
        _ => false,
    }
}

pub fn apply(actions: &[Action]) -> Vec<Action> {
    let mut ordered = actions.to_vec();
    ordered.sort_by_key(Action::order);
    let installing = installed_plugins(actions);
    let (stored, others): (Vec<Action>, Vec<Action>) = ordered
        .into_iter()
        .partition(|action| stored_without(action, &installing));
    let (installs, others): (Vec<Action>, Vec<Action>) = others
        .into_iter()
        .partition(|action| matches!(action, Action::Install { .. }));
    let mut failed: Vec<Action> = stored
        .into_iter()
        .filter(|action| !apply_one(action))
        .collect();
    failed.extend(
        installs
            .into_iter()
            .filter(|action| !apply_one(action) && !apply_one(action)),
    );
    failed.extend(others.into_iter().filter(|action| !apply_one(action)));
    let reloaded = touched_plugins(actions);

    if !reloaded.is_empty() {
        crate::lua::host::reload_all(&reloaded);
    }

    if !actions.is_empty() {
        follow_theme_schedule();
        crate::settings::navigator::refresh();
    }

    failed
}
