use astral_sync_format::{DEVICE_KEYS, is_own_theme};
use serde_json::{Map, Value, json};

use crate::plugins::on_disk::{Kept, Places};
use crate::plugins::storage::Storage;
use crate::support::base64::{decode_base64, encode_base64};

use crate::plugins::bundles::is_part;
use crate::plugins::files::valid_name;
use crate::plugins::marketplace::current_catalog;
use crate::plugins::repositories::{self, Repository};
use crate::settings::store::Store;

const FORMAT: i64 = 1;
pub const MAX_BACKUP: usize = 8 << 20;
pub const TOO_LARGE: &str = "backup exceeds 8 MiB";
const SIGNATURE_ROOM: usize = 1 << 10;
const MAX_PLUGIN_ID: usize = 128;
const MAX_SETTING_KEY: usize = 64;
const THEMES: &str = "themes";
const OWN_THEMES: &str = "own_themes";
const FILES: &str = "files";
const DATABASE: &str = "database";
const SAVED_PARTS: [&str; 3] = ["storage", FILES, DATABASE];
const ASK_PERMISSIONS: &str = "ask-permissions";

pub const KINDS: [(&str, &str); 8] = [
    ("plugin", "plugins"),
    ("theme", "themes"),
    ("icon-pack", "icon-packs"),
    ("emoji-pack", "emoji-packs"),
    ("font-pack", "font-packs"),
    ("sound-pack", "sound-packs"),
    ("shader", "shaders"),
    ("bundle", "bundles"),
];

pub struct Export {
    pub text: String,
    pub left_out: Vec<String>,
}

pub struct Import {
    pub installs: Vec<Value>,
    pub unlisted: Vec<Wanted>,
    pub sources: Vec<Repository>,
    pub themes: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub kind: &'static str,
    pub list: &'static str,
    pub id: String,
}

fn stays_on_device(key: &str) -> bool {
    key == ASK_PERMISSIONS || DEVICE_KEYS.contains(&key)
}

fn toml_value(value: &Value) -> Option<toml::Value> {
    match value {
        Value::Null => None,
        Value::Bool(flag) => Some(toml::Value::Boolean(*flag)),
        Value::Number(number) => number.as_i64().map(toml::Value::Integer).or_else(|| {
            if number.is_u64() {
                None
            } else {
                number.as_f64().map(toml::Value::Float)
            }
        }),
        Value::String(text) => Some(toml::Value::String(text.clone())),
        Value::Array(values) => Some(toml::Value::Array(
            values.iter().filter_map(toml_value).collect(),
        )),
        Value::Object(entries) => Some(toml::Value::Table(
            entries
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), toml_value(value)?)))
                .collect(),
        )),
    }
}

fn identifier(value: &Value) -> Option<&str> {
    value
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
}

fn local_identifiers(list: &str, values: &Value) -> Vec<Value> {
    values
        .as_array()
        .into_iter()
        .flatten()
        .filter(|value| {
            !value
                .get("bundled")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .filter(|value| !is_part(value))
        .filter_map(identifier)
        .filter(|id| list != THEMES || !is_own_theme(id))
        .map(|id| Value::String(id.to_owned()))
        .collect()
}

fn own_themes(installed: &Value) -> Vec<Value> {
    let themes = installed[THEMES].as_array().cloned().unwrap_or_default();

    crate::app::own_themes::own(themes).into_values().collect()
}

fn restored_themes(backup: &Value) -> Vec<Value> {
    backup
        .get(OWN_THEMES)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|theme| identifier(theme).is_some_and(is_own_theme))
        .filter(|theme| theme.get("colors").is_some_and(Value::is_object))
        .cloned()
        .collect()
}

fn marketplace(installed: &Value) -> Map<String, Value> {
    KINDS
        .iter()
        .map(|(_, list)| {
            (
                (*list).to_owned(),
                json!(local_identifiers(list, &installed[*list])),
            )
        })
        .collect()
}

fn encoded(backup: &Value) -> String {
    let table = toml_value(backup).unwrap_or(toml::Value::Table(toml::Table::new()));

    format!(
        "{}\n",
        toml::to_string(&table).unwrap_or_default().trim_end()
    )
}

fn largest_part(backup: &Value) -> Option<(String, &'static str)> {
    backup["plugins"]
        .as_object()?
        .iter()
        .flat_map(|(id, entry)| SAVED_PARTS.map(|part| (id, part, entry.get(part))))
        .filter_map(|(id, part, saved)| Some((id, part, saved?.to_string().len())))
        .max_by_key(|(_, _, size)| *size)
        .map(|(id, part, _)| (id.clone(), part))
}

fn fitted(mut backup: Value, limit: usize) -> Export {
    let mut text = encoded(&backup);
    let mut left_out = Vec::new();

    while text.len() > limit {
        let Some((id, part)) = largest_part(&backup) else {
            break;
        };

        if let Some(entry) = backup["plugins"][&id].as_object_mut() {
            entry.remove(part);
        }

        if !left_out.contains(&id) {
            left_out.push(id);
        }

        text = encoded(&backup);
    }

    Export { text, left_out }
}

fn keep_on_disk(entry: &mut Map<String, Value>, kept: &Kept) {
    if !kept.files.is_empty() {
        let files: Map<String, Value> = kept
            .files
            .iter()
            .map(|(name, contents)| (name.clone(), encode_base64(contents).into()))
            .collect();
        entry.insert(FILES.into(), Value::Object(files));
    }

    if let Some(database) = &kept.database {
        entry.insert(DATABASE.into(), encode_base64(database).into());
    }
}

/// Puts back an addon's files and database where the backup has some.
fn restore_on_disk(places: &Places, plugin: &str, entry: &Value) {
    let files = entry.get(FILES).and_then(Value::as_object);
    let database = entry.get(DATABASE).and_then(Value::as_str);

    if files.is_none() && database.is_none() {
        return;
    }

    let mut kept = places.read(plugin);

    if let Some(files) = files {
        kept.files = files
            .iter()
            .filter_map(|(name, contents)| Some((name.clone(), decode_base64(contents.as_str()?)?)))
            .collect();
    }

    if let Some(database) = database.and_then(decode_base64) {
        kept.database = Some(database);
    }

    places.replace(plugin, &kept);
}

pub fn export(
    store: &mut Store,
    storage: &Storage,
    places: Option<&Places>,
    version: &str,
    installed: &Value,
) -> Export {
    let mut astral = store
        .snapshot()
        .get("astral")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));

    if let Some(settings) = astral.as_object_mut() {
        settings.retain(|key, _| !stays_on_device(key));
    }

    let mut plugin_settings = Map::new();

    for plugin in installed["plugins"].as_array().into_iter().flatten() {
        let Some(id) = identifier(plugin) else {
            continue;
        };

        let mut entry = Map::new();
        entry.insert(
            "enabled".into(),
            Value::Bool(
                plugin
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
        );
        let values = saved_settings(store, id);

        if !values.is_empty() {
            entry.insert("settings".into(), Value::Object(values));
        }

        let stored = stored_values(storage, id);

        if !stored.is_empty() {
            entry.insert("storage".into(), Value::Object(stored));
        }

        if let Some(places) = places.filter(|places| places.used(id) <= MAX_BACKUP as u64) {
            keep_on_disk(&mut entry, &places.read(id));
        }

        plugin_settings.insert(id.to_owned(), Value::Object(entry));
    }

    let backup = json!({
        "format": FORMAT,
        "astral": version,
        "settings": astral,
        "plugins": plugin_settings,
        "marketplace": marketplace(installed),
        OWN_THEMES: own_themes(installed),
    });

    fitted(backup, MAX_BACKUP - SIGNATURE_ROOM)
}

/// Every setting an addon saved, also one it does not list because it is turned off.
fn saved_settings(store: &mut Store, plugin: &str) -> Map<String, Value> {
    let mut values = Map::new();

    if let Some(Value::Object(saved)) = store.get("plugins", &format!("{plugin}.setting")) {
        flatten(saved, "", &mut values);
    }

    values
}

fn flatten(saved: Map<String, Value>, prefix: &str, values: &mut Map<String, Value>) {
    for (key, value) in saved {
        let key = format!("{prefix}{key}");

        match value {
            Value::Object(inner) => flatten(inner, &format!("{key}."), values),
            value => {
                values.insert(key, value);
            }
        }
    }
}

fn stored_values(storage: &Storage, plugin: &str) -> Map<String, Value> {
    storage
        .keys(plugin)
        .into_iter()
        .filter_map(|key| storage.get(plugin, &key).map(|value| (key, value)))
        .collect()
}

fn restore_storage(storage: &Storage, plugin: &str, entry: &Value) {
    for (key, value) in entry
        .get("storage")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if !key.is_empty() {
            storage.set(plugin, key, value);
        }
    }
}

fn is_installed(values: &Value, wanted: &str) -> bool {
    values
        .as_array()
        .into_iter()
        .flatten()
        .any(|value| !is_part(value) && identifier(value) == Some(wanted))
}

fn missing(marketplace: Option<&Value>, installed: &Value) -> Vec<Wanted> {
    KINDS
        .iter()
        .flat_map(|(kind, list)| {
            marketplace
                .and_then(|marketplace| marketplace.get(list))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|id| !id.is_empty() && !is_installed(&installed[*list], id))
                .map(|id| Wanted {
                    kind,
                    list,
                    id: id.to_owned(),
                })
        })
        .collect()
}

/// Splits the addons a backup wants into packages to install and those the catalog lacks.
pub fn resolve(wanted: Vec<Wanted>, catalog: &Value) -> (Vec<Value>, Vec<Wanted>) {
    let mut installs = Vec::new();
    let mut unlisted = Vec::new();

    for addon in wanted {
        let package = catalog
            .get(addon.list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|entry| identifier(entry) == Some(&addon.id));

        match package {
            Some(package) => installs.push(json!({"kind": addon.kind, "package": package})),
            None => unlisted.push(addon),
        }
    }

    (installs, unlisted)
}

pub fn import(
    store: &mut Store,
    storage: &Storage,
    places: Option<&Places>,
    contents: &[u8],
    installed: &Value,
) -> Result<Import, &'static str> {
    if contents.len() > MAX_BACKUP {
        return Err(TOO_LARGE);
    }

    let backup = std::str::from_utf8(contents)
        .ok()
        .and_then(crate::support::toml_json::parse)
        .ok_or("not an astral backup")?;

    if backup.get("format").and_then(Value::as_i64) != Some(FORMAT) {
        return Err("not an astral backup");
    }

    for (key, value) in backup
        .get("settings")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if key != repositories::SETTING && !stays_on_device(key) {
            store.set("astral", key, value.clone());
        }
    }

    for (plugin, entry) in backup
        .get("plugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if plugin.is_empty() || plugin.len() > MAX_PLUGIN_ID || !entry.is_object() {
            continue;
        }

        if let Some(enabled) = entry.get("enabled").filter(|value| value.is_boolean()) {
            store.set("plugins", &format!("{plugin}.enabled"), enabled.clone());
        }

        for (key, value) in entry
            .get("settings")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if !key.is_empty() && key.len() <= MAX_SETTING_KEY {
                store.set("plugins", &format!("{plugin}.setting.{key}"), value.clone());
            }
        }

        restore_storage(storage, plugin, entry);

        if let Some(places) = places.filter(|_| valid_name(plugin)) {
            restore_on_disk(places, plugin, entry);
        }
    }

    store.save();
    let wanted = missing(backup.get("marketplace"), installed);
    let (installs, unlisted) = resolve(wanted, &current_catalog());
    let trusted = repositories::parse(store.get("astral", repositories::SETTING).as_ref());
    let sources = repositories::parse(backup["settings"].get(repositories::SETTING))
        .into_iter()
        .filter(|source| !repositories::trusts(&trusted, source))
        .collect();

    Ok(Import {
        installs,
        unlisted,
        sources,
        themes: restored_themes(&backup),
    })
}
