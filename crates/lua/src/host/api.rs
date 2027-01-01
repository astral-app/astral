use crate::enums::{Relationship, ScrollAlign};
use crate::plugins::capability::Capability;
use astral_pluto_vm::marks::{self, Marks};
use core::ffi::c_int;
use std::collections::BTreeSet;
use std::sync::{OnceLock, RwLock};

use serde_json::{Value, json};

use crate::api as lua;
use crate::discord::cache as discord;
use crate::handle::Lua;
use crate::plugins::database::{self as plugin_database, Cell};
use crate::plugins::files::{self as plugin_files, Written};
use crate::plugins::package::EVERY_SEND_API;
use crate::plugins::storage::{self as plugin_storage, Place, Storage};
use crate::support::bridge::epoch_ms;
use crate::support::playing::{Sound, Stop};
use crate::wire::loops;
use crate::wire::refresh_scope::Scope;

const STORAGE_LIMIT: usize = 512 << 10;
const MAXIMUM_JSON_TEXT: usize = 4 << 20;
const REDUCED_MOTION: &str = "reduced_motion";

static STORAGE_PATH: RwLock<String> = RwLock::new(String::new());
static STORAGE: OnceLock<Storage> = OnceLock::new();
static SYNCED_LISTENER: OnceLock<fn(&str, &str, bool)> = OnceLock::new();

/// Calls back with the plugin, the key and whether it was removed when a synced key changes.
pub fn on_synced_change(listener: fn(&str, &str, bool)) {
    let _ = SYNCED_LISTENER.set(listener);
}

pub use crate::api::Outcome;

pub(super) fn identifier(lua: &Lua) -> String {
    lua.plugin()
        .map(|plugin| plugin.identifier().to_owned())
        .unwrap_or_default()
}

pub(super) fn directory(lua: &Lua) -> String {
    lua.plugin()
        .map(|plugin| plugin.package.directory.clone())
        .unwrap_or_default()
}

use crate::host::Platform;
use crate::host::calendar::{Civil, Zone};
use crate::host::graphemes;
use crate::host::permission_prompt::{self, Decision};

use crate::host::switches::Switch;
use crate::host::{platform, platform_flag, stored_marks};

pub fn has_permission(lua: &Lua, capability: Capability) -> bool {
    let Some(plugin) = (unsafe { crate::host::plugin_of(lua).as_mut() }) else {
        return false;
    };

    let allowed = permission_prompt::decide(plugin, capability) == Decision::Granted;

    if allowed {
        plugin.used_permissions.insert(capability);
    }

    marks::add(capability.marks());

    allowed
}

pub fn require_declared(lua: &Lua, capability: Capability) -> Result<Decision, String> {
    let plugin = unsafe { crate::host::plugin_of(lua).as_mut() };
    let decision = plugin.as_deref().map_or(Decision::Denied, |plugin| {
        permission_prompt::decide(plugin, capability)
    });

    if decision == Decision::Denied {
        return Err(refusal(plugin.as_deref(), capability));
    }

    if let Some(plugin) = plugin {
        plugin.used_permissions.insert(capability);
    }

    Ok(decision)
}

const REFUSED: &str = "is turned off";
const WAITING: &str = "is waiting for an answer";

pub fn is_refusal(message: &str) -> bool {
    message.contains("permission '") && (message.contains(REFUSED) || message.contains(WAITING))
}

fn refusal(plugin: Option<&crate::host::Plugin>, capability: Capability) -> String {
    let declared = plugin
        .map(|plugin| plugin.package.permissions.as_slice())
        .unwrap_or_default();

    if declared.iter().any(|known| known == capability.value()) {
        return format!("permission '{}' {REFUSED}", capability.value());
    }

    format!(
        "permission '{}' is not declared in manifest.toml{}",
        capability.value(),
        crate::host::suggestions::permission_hint(declared, capability)
    )
}

pub fn require_permission(lua: &Lua, capability: Capability) -> Result<(), String> {
    if require_declared(lua, capability)? == Decision::Granted {
        return Ok(());
    }

    if let Some(plugin) = unsafe { crate::host::plugin_of(lua).as_ref() } {
        permission_prompt::refuse_until_answered(plugin);
    }

    Err(format!("permission '{}' {WAITING}", capability.value()))
}

pub fn require_internal(lua: &Lua, call: &str) -> Result<(), String> {
    require_permission(lua, Capability::Internal)?;

    if unsafe { crate::host::plugin_of(lua).as_ref() }.is_some_and(|plugin| plugin.internal) {
        Ok(())
    } else {
        Err(format!(
            "{call} is only available to astral's internal plugins"
        ))
    }
}

pub fn set_storage_path(path: &str) {
    *STORAGE_PATH
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = path.to_owned();
}

pub fn stored(identifier: &str) -> Vec<(String, Value)> {
    let storage = storage();

    storage
        .keys(identifier)
        .into_iter()
        .filter_map(|key| {
            let value = storage.get(identifier, &key)?;
            Some((key, value))
        })
        .collect()
}

pub fn remove_storage(identifier: &str) {
    storage().remove_all(identifier);

    if let Some(root) = files_root() {
        plugin_files::remove_all(&root, identifier);
    }

    if let Some(root) = databases_root() {
        plugin_database::remove(&plugin_database::path(&root, identifier));
    }
}

/// Where addons keep their files and their databases.
pub fn saved_places() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
    Some((files_root()?, databases_root()?))
}

fn databases_root() -> Option<std::path::PathBuf> {
    files_root().and_then(|files| files.parent().map(|parent| parent.join("plugin-databases")))
}

pub fn picked_files_root() -> Option<std::path::PathBuf> {
    files_root().and_then(|files| files.parent().map(|parent| parent.join("picked-files")))
}

pub(super) fn notes_root() -> Option<std::path::PathBuf> {
    files_root().and_then(|files| files.parent().map(|parent| parent.join("notes")))
}

fn files_root() -> Option<std::path::PathBuf> {
    let path = STORAGE_PATH
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();

    std::path::Path::new(&path)
        .parent()
        .map(|parent| parent.join("plugin-files"))
}

pub fn storage_usage(identifier: &str) -> (u64, u64) {
    let files = files_root().map_or(0, |root| plugin_files::used(&root, identifier));
    let database = databases_root().map_or(0, |root| {
        plugin_database::used(&plugin_database::path(&root, identifier))
    });

    (
        storage().used(identifier) as u64 + files + database,
        STORAGE_LIMIT as u64 + plugin_files::QUOTA + plugin_database::QUOTA,
    )
}

pub fn decode_json(lua: &mut Lua) -> Outcome {
    let text = lua.check_bytes(1)?;

    if text.len() > MAXIMUM_JSON_TEXT {
        return Err("astral.json.decode: text exceeds 4 MB".into());
    }

    let Ok(value) = serde_json::from_slice::<Value>(text) else {
        return Ok(0);
    };

    let watched = crate::missing_fields::number_of(text);
    lua.push_json(&value, 0);

    if let Some(number) = watched {
        crate::missing_fields::mark(lua, &value, number);
    }

    Ok(1)
}

pub fn mark_json_array(lua: &mut Lua) -> Outcome {
    let kind = lua.kind(1);

    if kind == lua::Type::None {
        lua.new_table();
    } else if kind != lua::Type::Table {
        return Err(format!(
            "bad argument #1 (table expected, got {})",
            kind.name()
        ));
    }

    lua.set_top(1);
    lua.mark_json_array(1);

    Ok(1)
}

fn encode(value: &Value, indent: Option<usize>) -> String {
    let Some(indent) = indent else {
        return value.to_string();
    };

    let spaces = vec![b' '; indent];
    let mut output = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&spaces);
    let mut serializer = serde_json::Serializer::with_formatter(&mut output, formatter);

    if serde::Serialize::serialize(value, &mut serializer).is_err() {
        return value.to_string();
    }

    String::from_utf8(output).unwrap_or_default()
}

pub fn encode_json(lua: &mut Lua) -> Outcome {
    let Some(value) = lua.to_json(1, 0) else {
        return Err("astral.json.encode: value is not JSON-compatible".into());
    };

    let mut indent = None;

    if lua.is_table(2) {
        lua.get_field(2, "indent");

        if lua.is_integer(-1) {
            indent = Some(lua.to_integer(-1).clamp(0, 8) as usize);
        }

        lua.pop(1);
    }

    let text = encode(&value, indent);
    lua.push_str(&text);

    Ok(1)
}

/// Encodes a value the plugin decoded from `original`, with the nulls Lua dropped put back.
pub fn encode_json_like(lua: &mut Lua) -> Outcome {
    let Some(mut value) = lua.to_json(1, 0) else {
        return Err("value is not JSON-compatible".into());
    };

    if let Ok(original) = serde_json::from_slice::<Value>(lua.check_bytes(2)?) {
        crate::json::restore_shape(&original, &mut value);
    }

    lua.push_str(&value.to_string());

    Ok(1)
}

pub fn decode_toml(lua: &mut Lua) -> Outcome {
    let text = lua.check_bytes(1)?;

    if text.len() > MAXIMUM_JSON_TEXT {
        return Err("astral.toml.decode: text exceeds 4 MB".into());
    }

    let Some(value) = core::str::from_utf8(text)
        .ok()
        .and_then(|text| toml::from_str::<Value>(text).ok())
    else {
        return Ok(0);
    };

    lua.push_json(&value, 0);

    Ok(1)
}

pub fn encode_toml(lua: &mut Lua) -> Outcome {
    let Some(value @ Value::Object(_)) = lua.to_json(1, 0) else {
        return Err("astral.toml.encode: value is not a table of TOML values".into());
    };

    let text =
        toml::to_string_pretty(&value).map_err(|error| format!("astral.toml.encode: {error}"))?;
    lua.push_str(&text);

    Ok(1)
}

pub fn time_now(lua: &mut Lua) -> Outcome {
    lua.push_integer(epoch_ms());

    Ok(1)
}

pub fn gateway_timestamp(milliseconds: i64) -> String {
    let at = Civil::at(milliseconds);

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}000+00:00",
        at.year, at.month, at.day, at.hour, at.minute, at.second, at.millisecond
    )
}

pub fn time_iso(lua: &mut Lua) -> Outcome {
    let milliseconds = if lua.is_integer(1) {
        lua.to_integer(1)
    } else {
        epoch_ms()
    };

    let (zone, suffix) = if lua.table_flag(2, "local_time") {
        (Zone::Local, "")
    } else {
        (Zone::Utc, " UTC")
    };

    let at = zone.civil(milliseconds);

    lua.push_str(&format!(
        "{:04}-{:02}-{:02} {:02}:{:02}{suffix}",
        at.year, at.month, at.day, at.hour, at.minute
    ));

    Ok(1)
}

pub fn opened_storage() -> Option<&'static Storage> {
    STORAGE.get()
}

pub fn storage() -> &'static Storage {
    STORAGE.get_or_init(|| {
        Storage::open(
            &STORAGE_PATH
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
            STORAGE_LIMIT,
        )
    })
}

fn available_storage(lua: &Lua) -> Result<&'static Storage, String> {
    lua.require_permission(Capability::Storage)?;
    let storage = storage();

    if storage.available() {
        Ok(storage)
    } else {
        Err("astral.storage is unavailable".into())
    }
}

const ACCOUNT_KEY_PREFIX: char = '\u{1f}';

fn account_prefix(function: &str) -> Result<String, String> {
    let user = super::host().current_user_id.clone();

    if user.is_empty() {
        return Err(format!("{function}: no account has signed in yet"));
    }

    Ok(account_key(&user, ""))
}

/// Where a plugin's value for one account is stored.
pub fn account_key(account: &str, key: &str) -> String {
    format!("{ACCOUNT_KEY_PREFIX}{account}/{key}")
}

/// Stores a value astral keeps for a plugin, within the plugin's own limit.
pub fn keep_for(plugin: &super::Plugin, stored: &str, value: &Value) -> bool {
    let limit = plugin.package.storage_limit.unwrap_or(STORAGE_LIMIT);
    let outcome = storage().set_within(plugin.identifier(), stored, value, limit);

    matches!(outcome, plugin_storage::SAVED | plugin_storage::REMOVED)
}

fn read_stored(lua: &mut Lua, stored: &str) -> Outcome {
    let storage = available_storage(lua)?;

    match storage.get(&identifier(lua), stored) {
        Some(value) => {
            stored_marks::give_back(lua, Place::Storage, stored);
            lua.push_json(&value, 0);
        }
        None => lua.push_value(2),
    }

    Ok(1)
}

fn declared_storage_limit(lua: &Lua) -> Option<usize> {
    unsafe { super::plugin_of(lua).as_ref() }?
        .package
        .storage_limit
}

fn announce_synced(lua: &Lua, key: &str, removed: bool) {
    let Some(plugin) = lua.plugin() else { return };

    if let Some(listener) = SYNCED_LISTENER.get()
        && plugin
            .package
            .synced_storage
            .iter()
            .any(|synced| synced == key)
    {
        listener(plugin.identifier(), key, removed);
    }
}

fn write_stored(lua: &mut Lua, stored: &str, key: &str, function: &str) -> Outcome {
    let storage = available_storage(lua)?;

    let Some(value) = lua.to_json(2, 0) else {
        return Err(format!(
            "{function}: '{key}' holds a value that cannot be stored"
        ));
    };

    let plugin = identifier(lua);
    let limit = declared_storage_limit(lua).unwrap_or(STORAGE_LIMIT);

    match storage.set_within(&plugin, stored, &value, limit) {
        outcome @ (plugin_storage::SAVED | plugin_storage::REMOVED) => {
            announce_synced(lua, stored, outcome == plugin_storage::REMOVED);
            keep_stored_marks(lua, stored, outcome == plugin_storage::REMOVED);

            if super::growth::grows(&plugin, stored, storage.used_by(&plugin, stored)) {
                let warning = format!(
                    "{plugin}: storage: '{key}' gets bigger every time it is saved; remove old entries, or it reaches the limit of {} KB",
                    limit.min(STORAGE_LIMIT) >> 10
                );
                crate::support::log::log(crate::support::log::WARNING, "plugin", &warning);
                super::developer_log(&warning);
            }

            Ok(0)
        }
        plugin_storage::OVER_LIMIT => Err(format!(
            "astral.storage: {plugin} would exceed {} KB",
            limit.min(STORAGE_LIMIT) >> 10
        )),
        _ => Err(format!("{function}: could not save '{key}'")),
    }
}

fn keep_stored_marks(lua: &Lua, stored: &str, removed: bool) {
    let (value, key) = if removed {
        (Marks::NONE, Marks::NONE)
    } else {
        (marks::current(), lua.marks_at(1))
    };

    stored_marks::keep(lua, Place::Storage, stored, value);
    stored_marks::keep(lua, Place::StorageKey, stored, key);
}

fn remove_stored(lua: &mut Lua, stored: &str) -> Outcome {
    let storage = available_storage(lua)?;
    storage.remove(&identifier(lua), stored);
    announce_synced(lua, stored, true);
    keep_stored_marks(lua, stored, true);

    Ok(0)
}

fn push_keys(lua: &mut Lua, prefix: &str, keys: &[String]) -> Outcome {
    lua.create_table(keys.len() as c_int, 0);

    for (position, key) in keys.iter().enumerate() {
        let marks = stored_marks::of_key(lua, &format!("{prefix}{key}"));
        let _marked = marks::Scope::with(marks::current() | marks);
        lua.push_str(key);
        lua.raw_set_index(-2, position as i64 + 1);
    }

    Ok(1)
}

pub fn storage_get(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    read_stored(lua, &key)
}

pub fn storage_set(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    write_stored(lua, &key, &key, "astral.storage.set")
}

pub fn storage_remove(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    remove_stored(lua, &key)
}

pub fn storage_keys(lua: &mut Lua) -> Outcome {
    let storage = available_storage(lua)?;
    let keys: Vec<String> = storage
        .keys(&identifier(lua))
        .into_iter()
        .filter(|key| !key.starts_with(ACCOUNT_KEY_PREFIX))
        .collect();

    push_keys(lua, "", &keys)
}

pub fn storage_used(lua: &mut Lua) -> Outcome {
    let storage = available_storage(lua)?;
    lua.push_integer(storage.used(&identifier(lua)) as i64);

    Ok(1)
}

pub fn storage_limit(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let limit = declared_storage_limit(lua)
        .unwrap_or(STORAGE_LIMIT)
        .min(STORAGE_LIMIT);
    lua.push_integer(limit as i64);

    Ok(1)
}

pub fn account_storage_get(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    let prefix = account_prefix("astral.storage.account.get")?;
    read_stored(lua, &(prefix + &key))
}

pub fn account_storage_set(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    let prefix = account_prefix("astral.storage.account.set")?;
    write_stored(lua, &(prefix + &key), &key, "astral.storage.account.set")
}

pub fn account_storage_remove(lua: &mut Lua) -> Outcome {
    available_storage(lua)?;
    let key = lua.check_text(1)?;
    let prefix = account_prefix("astral.storage.account.remove")?;
    remove_stored(lua, &(prefix + &key))
}

pub fn account_storage_keys(lua: &mut Lua) -> Outcome {
    let storage = available_storage(lua)?;
    let prefix = account_prefix("astral.storage.account.keys")?;
    let keys: Vec<String> = storage
        .keys(&identifier(lua))
        .into_iter()
        .filter_map(|key| key.strip_prefix(&prefix).map(str::to_owned))
        .collect();

    push_keys(lua, &prefix, &keys)
}

fn plugin_files_place(lua: &Lua, function: &str) -> Result<(std::path::PathBuf, String), String> {
    lua.require_permission(Capability::Storage)?;
    let plugin = identifier(lua);

    match files_root() {
        Some(root) if plugin_files::valid_name(&plugin) => Ok((root, plugin)),
        _ => Err(format!("{function}: file storage is unavailable")),
    }
}

fn file_name(lua: &Lua, function: &str) -> Result<String, String> {
    let name = lua.check_text(1)?;

    if plugin_files::valid_name(&name) {
        Ok(name)
    } else {
        Err(format!(
            "{function}: names are 1 to 128 letters, digits, '.', '_' or '-', not starting with '.'"
        ))
    }
}

pub fn files_write(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.write")?;
    let name = file_name(lua, "astral.files.write")?;
    let data = lua.check_bytes(2)?;

    match plugin_files::write(&root, &plugin, &name, data) {
        Written::Saved => {
            stored_marks::keep(lua, Place::File, &name, marks::current());
            flag(lua, true)
        }
        Written::OverQuota => Err(format!(
            "astral.files.write: {plugin} would exceed {} MB of files",
            plugin_files::QUOTA >> 20
        )),
        Written::TooMany => Err("astral.files.write: at most 256 files per plugin".into()),
        Written::Failed => Err(format!("astral.files.write: could not save '{name}'")),
    }
}

pub fn files_read(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.read")?;
    let name = file_name(lua, "astral.files.read")?;

    match plugin_files::read(&root, &plugin, &name) {
        Some(data) => {
            stored_marks::give_back(lua, Place::File, &name);
            lua.push_bytes(&data);
        }
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn files_info(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.info")?;
    let name = file_name(lua, "astral.files.info")?;
    let info = plugin_files::info(&root, &plugin, &name).map(
        |info| serde_json::json!({"name": name, "size": info.size, "modified": info.modified_ms}),
    );
    push_optional_json(lua, info);

    Ok(1)
}

pub fn files_remove(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.remove")?;
    let name = file_name(lua, "astral.files.remove")?;
    let removed = plugin_files::remove(&root, &plugin, &name);

    if removed {
        stored_marks::keep(lua, Place::File, &name, Marks::NONE);
    }

    flag(lua, removed)
}

enum Parameter {
    Null,
    Integer(i64),
    Float(f64),
    Text(Vec<u8>),
}

fn database_file(lua: &Lua, function: &str) -> Result<std::path::PathBuf, String> {
    lua.require_permission(Capability::Storage)?;
    let plugin = identifier(lua);

    match databases_root() {
        Some(root) if plugin_files::valid_name(&plugin) => {
            Ok(plugin_database::path(&root, &plugin))
        }
        _ => Err(format!("{function}: the database is unavailable")),
    }
}

fn parameters(lua: &mut Lua, function: &str) -> Result<Vec<Parameter>, String> {
    if lua.is_none_or_nil(2) {
        return Ok(Vec::new());
    }

    lua.check_type(2, lua::Type::Table)?;
    let count = lua.raw_len(2);
    let mut found = Vec::with_capacity(count as usize);

    for position in 1..=count as i64 {
        let kind = lua.raw_get_index(2, position);

        let parameter = match kind {
            lua::Type::Nil => Parameter::Null,
            lua::Type::Boolean => Parameter::Integer(i64::from(lua.to_bool(-1))),
            lua::Type::Number if lua.is_integer(-1) => Parameter::Integer(lua.to_integer(-1)),
            lua::Type::Number => Parameter::Float(lua.to_number(-1)),
            lua::Type::String => Parameter::Text(lua.bytes(-1).unwrap_or_default().to_vec()),
            _ => {
                lua.pop(1);
                return Err(format!(
                    "{function}: parameter {position} must be nil, a boolean, a number or a string"
                ));
            }
        };

        lua.pop(1);
        found.push(parameter);
    }

    Ok(found)
}

fn bound(parameters: &[Parameter]) -> Vec<crate::support::sqlite_api::Bound<'_>> {
    use crate::support::sqlite_api::Bound;

    parameters
        .iter()
        .map(|parameter| match parameter {
            Parameter::Null => Bound::Null,
            Parameter::Integer(number) => Bound::Integer(*number),
            Parameter::Float(number) => Bound::Float(*number),
            Parameter::Text(text) => Bound::Text(text),
        })
        .collect()
}

/// Names a failed statement, and starts the addon again once its database had to be replaced.
fn database_answer<T>(lua: &Lua, function: &str, answer: Result<T, String>) -> Result<T, String> {
    answer.map_err(|error| {
        if error == plugin_database::STARTED_ANEW {
            let plugin = identifier(lua);
            crate::support::executor::after(std::time::Duration::ZERO, move || {
                crate::host::reload(&plugin);
            });
        }

        format!("{function}: {error}")
    })
}

pub fn db_query(lua: &mut Lua) -> Outcome {
    let file = database_file(lua, "astral.db.query")?;
    let sql = lua.check_text(1)?;
    let values = parameters(lua, "astral.db.query")?;
    let rows = plugin_database::query(&file, &sql, &bound(&values));
    stored_marks::follow_tables(lua, marks::current(), &plugin_database::take_touched());
    let rows = database_answer(lua, "astral.db.query", rows)?;
    lua.create_table(rows.len() as c_int, 0);

    for (position, row) in rows.iter().enumerate() {
        lua.create_table(0, row.len() as c_int);

        for (name, cell) in row {
            match cell {
                Cell::Null => continue,
                Cell::Integer(number) => lua.push_integer(*number),
                Cell::Float(number) => lua.push_number(*number),
                Cell::Text(text) => lua.push_bytes(text),
            }

            lua.set_field(-2, name);
        }

        lua.raw_set_index(-2, position as i64 + 1);
    }

    Ok(1)
}

pub fn db_exec(lua: &mut Lua) -> Outcome {
    let file = database_file(lua, "astral.db.exec")?;
    let sql = lua.check_text(1)?;
    let values = parameters(lua, "astral.db.exec")?;
    let changed = plugin_database::execute(&file, &sql, &bound(&values));
    stored_marks::follow_tables(lua, marks::current(), &plugin_database::take_touched());
    let changed = database_answer(lua, "astral.db.exec", changed)?;
    lua.push_integer(changed);

    Ok(1)
}

pub fn files_list(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.list")?;
    let listed: Vec<Value> = plugin_files::list(&root, &plugin)
        .into_iter()
        .map(|(name, size)| serde_json::json!({"name": name, "size": size}))
        .collect();
    lua.push_json(&Value::Array(listed), 0);

    Ok(1)
}

pub fn files_usage(lua: &mut Lua) -> Outcome {
    let (root, plugin) = plugin_files_place(lua, "astral.files.usage")?;
    let usage = serde_json::json!({"used": plugin_files::used(&root, &plugin), "quota": plugin_files::QUOTA});
    lua.push_json(&usage, 0);

    Ok(1)
}

pub fn push_optional_json(lua: &mut Lua, value: Option<impl core::borrow::Borrow<Value>>) {
    match value {
        Some(value) => lua.push_json(value.borrow(), 0),
        None => lua.push_nil(),
    }
}

fn push_optional_text(lua: &mut Lua, value: Option<String>) {
    match value {
        Some(value) => lua.push_str(&value),
        None => lua.push_nil(),
    }
}

pub fn optional_text(lua: &Lua, index: c_int) -> Option<String> {
    let kind = lua.kind(index);

    (kind == lua::Type::String || kind == lua::Type::Number)
        .then(|| lua.text(index).unwrap_or_default())
}

pub fn discord_guild(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let id = lua.check_text(1)?;
    push_optional_json(lua, discord::guild(&id));

    Ok(1)
}

pub fn discord_guilds(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    lua.push_json(&discord::guilds(), 0);

    Ok(1)
}

pub fn discord_me(lua: &mut Lua) -> Outcome {
    push_optional_text(lua, discord::current_user());

    Ok(1)
}

pub fn discord_emoji(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMessages)?;
    let id = lua.check_text(1)?;
    push_optional_json(lua, discord::emoji(&id));

    Ok(1)
}

pub fn discord_sticker(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let id = lua.check_text(1)?;
    push_optional_json(lua, discord::sticker(&id));

    Ok(1)
}

pub fn discord_emoji_named(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let name = lua.check_text(1)?;
    let guild_id = optional_text(lua, 2);
    push_optional_json(lua, discord::emoji_named(&name, guild_id.as_deref()));

    Ok(1)
}

pub fn discord_member(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMembers)?;
    let (guild, user) = (lua.check_text(1)?, lua.check_text(2)?);
    push_optional_json(lua, discord::member(&guild, &user));

    Ok(1)
}

pub fn discord_channel_guild(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let channel = lua.check_text(1)?;
    push_optional_text(lua, discord::channel_guild(&channel));

    Ok(1)
}

pub fn discord_user(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordUsers)?;
    let user = lua.check_text(1)?;
    push_optional_json(lua, discord::user(&user));

    Ok(1)
}

pub fn discord_nickname(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordRelationships)?;
    let user = lua.check_text(1)?;
    push_optional_text(lua, discord::friend_nickname(&user));

    Ok(1)
}

pub fn discord_relationship(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordRelationships)?;
    let user = lua.check_text(1)?;
    let relationship = discord::relationship_type(&user).and_then(Relationship::from_discord);

    push_optional_text(
        lua,
        relationship.map(|relationship| relationship.value().to_owned()),
    );

    Ok(1)
}

pub fn discord_ignored(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordRelationships)?;
    let user = lua.check_text(1)?;
    lua.push_bool(discord::user_ignored(&user));

    Ok(1)
}

pub fn discord_muted(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let channel = lua.check_text(1)?;
    let now = gateway_timestamp(crate::support::bridge::epoch_ms());
    lua.push_bool(discord::channel_muted(&channel, &now));

    Ok(1)
}

pub fn discord_read_state(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordGuilds)?;
    let channel = lua.check_text(1)?;
    push_optional_json(lua, discord::read_state(&channel));

    Ok(1)
}

pub fn discord_message(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMessages)?;
    let (channel, message) = (lua.check_text(1)?, lua.check_text(2)?);
    let mut found = discord::message(&channel, &message);

    if !lua.has_permission(Capability::DiscordMessagesContent)
        && let Some(object) = found
            .as_mut()
            .and_then(|found| std::sync::Arc::make_mut(found).as_object_mut())
    {
        object.remove("content");
    }

    push_optional_json(lua, found);

    Ok(1)
}

fn stored_permissions(table: &str) -> &'static [Capability] {
    match table {
        "members" => &[Capability::DiscordMembers],
        "users" => &[Capability::DiscordUsers],
        "relationships" => &[Capability::DiscordRelationships],
        "messages" => &[
            Capability::DiscordMessages,
            Capability::DiscordMessagesContent,
        ],
        "message_channels" => &[Capability::DiscordMessages],
        _ => &[Capability::DiscordGuilds],
    }
}

fn stored_table(lua: &Lua, function: &str) -> Result<String, String> {
    let table = lua.check_text(1)?;

    if !discord::STORED_TABLES.contains(&table.as_str()) {
        return Err(format!(
            "{function}: table is one of {}",
            discord::STORED_TABLES.join(", ")
        ));
    }

    for capability in stored_permissions(&table) {
        lua.require_permission(*capability)?;
    }

    Ok(table)
}

pub fn discord_stored(lua: &mut Lua) -> Outcome {
    let table = stored_table(lua, "astral.discord.stored")?;
    let key = lua.check_text(2)?;
    push_optional_json(lua, discord::stored(&table, &key));

    Ok(1)
}

const DEFAULT_STORED_SCAN: usize = 50;

pub fn discord_stored_scan(lua: &mut Lua) -> Outcome {
    let table = stored_table(lua, "astral.discord.stored_scan")?;
    let prefix = optional_text(lua, 2).unwrap_or_default();
    let limit = lua
        .is_integer(3)
        .then(|| lua.to_integer(3))
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(DEFAULT_STORED_SCAN);
    let after = optional_text(lua, 4).unwrap_or_default();
    let rows: Vec<Value> = discord::stored_scan(&table, &prefix, limit, &after)
        .into_iter()
        .map(|(key, value)| serde_json::json!({ "key": key, "value": value }))
        .collect();
    lua.push_json(&Value::Array(rows), 0);

    Ok(1)
}

pub fn discord_raw_message(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMessages)?;
    lua.require_permission(Capability::DiscordMessagesContent)?;
    let (channel, message) = (lua.check_text(1)?, lua.check_text(2)?);
    push_optional_json(lua, discord::raw_message(&channel, &message));

    Ok(1)
}

const DEFAULT_SEARCH_RESULTS: usize = 25;

/// Whether the plugin expects its send function to see edits, forum posts and new threads too.
pub fn hooks_every_send(lua: &mut Lua) -> Outcome {
    let is_new = lua
        .plugin()
        .is_some_and(|plugin| plugin.package.min_api_version >= EVERY_SEND_API);
    lua.push_bool(is_new);

    Ok(1)
}

pub fn refusal_text(lua: &mut Lua) -> Outcome {
    lua.push_str(crate::support::translations::tr("ASTRAL_ADDON_UNSENT"));

    Ok(1)
}

fn message_search_directory() -> Option<std::path::PathBuf> {
    files_root()?
        .parent()
        .map(|parent| parent.join("message-search"))
}

/// Deletes what message search kept about accounts that Discord no longer stores.
pub fn forget_searches_of_gone_accounts() {
    if let Some(directory) = message_search_directory() {
        crate::discord::search::forget_gone_accounts(&directory);
    }
}

pub fn messages_search(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordMessagesContent)?;
    let query = lua.check_text(1)?;
    let options = lua.to_json(2, 0).unwrap_or(Value::Null);
    let channel = options
        .get("channel_id")
        .and_then(Value::as_str)
        .filter(|channel| snowflake_text(channel));
    let limit = options
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|limit| usize::try_from(limit).ok())
        .unwrap_or(DEFAULT_SEARCH_RESULTS);
    let directory =
        message_search_directory().ok_or("astral.messages.search: storage is not ready")?;

    match crate::discord::search::search(&directory, &query, channel, limit) {
        Ok(found) => {
            lua.push_json(&Value::Array(found.messages), 0);
            lua.push_bool(found.catching_up);
        }
        Err(error) => {
            crate::host::developer_log(&format!("Failed to search messages: {error}"));
            lua.push_json(&Value::Array(Vec::new()), 0);
            lua.push_bool(false);
        }
    }

    Ok(2)
}

pub fn discord_permissions(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::DiscordPermissions)?;
    let (guild, user) = (lua.check_text(1)?, lua.check_text(2)?);
    let channel = optional_text(lua, 3);

    match discord::permissions(&guild, &user, channel.as_deref()) {
        Some(granted) => lua.push_integer(granted as i64),
        None => lua.push_nil(),
    }

    Ok(1)
}

fn snowflake_text(value: &str) -> bool {
    !value.is_empty() && value.len() <= 20 && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn openable_url(url: &str) -> bool {
    url.len() <= 2048 && (url.starts_with("https://") || url.starts_with("discord://"))
}

pub(crate) fn field_text(lua: &mut Lua, index: c_int, field: &str) -> Option<String> {
    if !lua.is_table(index) {
        return None;
    }

    lua.get_field(index, field);
    let value = optional_text(lua, -1);
    lua.pop(1);

    value
}

pub fn table_number(lua: &mut Lua, index: c_int, field: &str) -> Option<f64> {
    if !lua.is_table(index) {
        return None;
    }

    lua.get_field(index, field);
    let kind = lua.kind(-1);
    let converted = lua.is_number(-1);
    let number = lua.to_number(-1);
    lua.pop(1);

    (kind == lua::Type::Number || (kind == lua::Type::String && converted)).then_some(number)
}

fn flag(lua: &mut Lua, value: bool) -> Outcome {
    lua.push_bool(value);

    Ok(1)
}

pub fn channel_link(channel: &str, message: &str) -> String {
    let guild = discord::channel_guild(channel)
        .filter(|guild| snowflake_text(guild))
        .unwrap_or_else(|| "@me".into());
    let mut link = format!("https://discord.com/channels/{guild}/{channel}");

    if !message.is_empty() {
        link.push('/');
        link.push_str(message);
    }

    link
}

pub fn ui_tooltip(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiToasts)?;
    let text = lua.check_text(1)?;

    if text.is_empty() || super::ui::letters(text.as_bytes()) > 240 {
        return Err("astral.ui.tooltip: text must be 1 to 240 characters".into());
    }

    match platform(crate::host::platform_call::Call::ShowTooltip { text: &text }) {
        Platform::Missing => {
            Err("astral.ui.tooltip: tooltips are unavailable on this build".into())
        }
        Platform::Threw => Err("astral.ui.tooltip: could not show the tooltip".into()),
        Platform::Value(_) => Ok(0),
    }
}

const CLIPBOARD_TEXT_LIMIT: usize = 32 << 10;

pub fn ui_copy(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiClipboard)?;
    let text = lua.check_bytes(1)?;

    if text.len() > CLIPBOARD_TEXT_LIMIT {
        return Err("astral.ui.copy: text exceeds 32 KiB".into());
    }

    match platform(crate::host::platform_call::Call::WriteClipboard {
        text: &String::from_utf8_lossy(text),
    }) {
        Platform::Missing => Err("astral.ui.copy: clipboard is unavailable on this build".into()),
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

const CLIPBOARD_IMAGE_LIMIT: usize = 8 << 20;

fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub fn ui_copy_image(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiClipboard)?;
    let bytes = lua.check_bytes(1)?;

    if bytes.len() > CLIPBOARD_IMAGE_LIMIT {
        return Err("astral.ui.copy_image: the image exceeds 8 MiB".into());
    }

    let Some(mime) = image_mime(bytes) else {
        return Err("astral.ui.copy_image: expected PNG, JPEG, GIF or WebP bytes".into());
    };

    let encoded = super::install::encode_base64(bytes);

    match platform(crate::host::platform_call::Call::WriteClipboardImage {
        encoded: &encoded,
        mime,
    }) {
        Platform::Missing => {
            Err("astral.ui.copy_image: copying images is unavailable on this build".into())
        }
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

pub fn ui_paste(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiClipboard)?;

    match platform(crate::host::platform_call::Call::ReadClipboard) {
        Platform::Missing => Err("astral.ui.paste: clipboard is unavailable on this build".into()),
        Platform::Value(Value::String(text)) => {
            lua.push_str(&text[..text.floor_char_boundary(CLIPBOARD_TEXT_LIMIT)]);
            Ok(1)
        }
        _ => Ok(0),
    }
}

pub fn ui_open(lua: &mut Lua) -> Outcome {
    let url = lua.check_text(1)?;

    if !openable_url(&url) {
        return Err("astral.ui.open: only https:// and discord:// links up to 2048 bytes".into());
    }

    match platform(crate::host::platform_call::Call::OpenUrl { url: &url }) {
        Platform::Missing => {
            Err("astral.ui.open: opening links is unavailable on this build".into())
        }
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

pub fn ui_haptic(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiHaptics)?;
    let strength = lua.check_text(1)?;

    if !matches!(strength.as_str(), "light" | "medium" | "heavy") {
        return Err("astral.ui.haptic: strength must be light, medium or heavy".into());
    }

    match platform(crate::host::platform_call::Call::TriggerHaptic {
        strength: &strength,
    }) {
        Platform::Missing => Err("astral.ui.haptic: haptics are unavailable on this build".into()),
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

const MAX_SECRET_KEY: usize = 64;
const MAX_SECRET_VALUE: usize = 8192;

fn secret_name(lua: &Lua, function: &str) -> Result<String, String> {
    lua.require_permission(Capability::Secrets)?;
    let key = lua.check_text(1)?;
    let valid = !key.is_empty()
        && key.len() <= MAX_SECRET_KEY
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'));

    if !valid {
        return Err(format!(
            "{function}: key must be 1 to 64 letters, digits, '_', '-' or '.'"
        ));
    }

    Ok(format!("{}/{key}", identifier(lua)))
}

pub fn secrets_get(lua: &mut Lua) -> Outcome {
    let name = secret_name(lua, "astral.secrets.get")?;
    let key = lua.check_text(1)?;

    match platform(crate::host::platform_call::Call::ReadSecret { name: &name }) {
        Platform::Missing => {
            Err("astral.secrets.get: secure storage is unavailable on this build".into())
        }
        Platform::Value(Value::String(value)) => {
            crate::support::secret_mask::remember(&value);
            super::kept_secrets::found(&identifier(lua), &key);
            lua.push_str(&value);
            Ok(1)
        }
        _ => {
            if let Some(plugin) = lua.plugin() {
                super::kept_secrets::missing(plugin, &key);
            }

            lua.push_nil();
            Ok(1)
        }
    }
}

fn write_secret(lua: &mut Lua, name: &str, value: &str, function: &str) -> Outcome {
    match platform(crate::host::platform_call::Call::WriteSecret { name, value }) {
        Platform::Missing => Err(format!(
            "{function}: secure storage is unavailable on this build"
        )),
        reply => {
            let written = matches!(reply, Platform::Value(Value::Bool(true)));

            if written {
                let (plugin, key) = (identifier(lua), lua.check_text(1)?);

                if value.is_empty() {
                    super::kept_secrets::removed(&plugin, &key);
                } else {
                    super::kept_secrets::found(&plugin, &key);
                }
            }

            flag(lua, written)
        }
    }
}

pub fn secrets_set(lua: &mut Lua) -> Outcome {
    let name = secret_name(lua, "astral.secrets.set")?;
    let value = lua.check_text(2)?;

    if value.is_empty() || value.len() > MAX_SECRET_VALUE {
        return Err("astral.secrets.set: value must be 1 to 8192 bytes; use astral.secrets.delete to remove it".into());
    }

    crate::support::secret_mask::remember(&value);

    write_secret(lua, &name, &value, "astral.secrets.set")
}

pub fn secrets_delete(lua: &mut Lua) -> Outcome {
    let name = secret_name(lua, "astral.secrets.delete")?;

    write_secret(lua, &name, "", "astral.secrets.delete")
}

const MAX_ANNOUNCEMENT: usize = 1000;

pub fn ui_announce(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;

    if text.trim().is_empty() || super::ui::letters(text.as_bytes()) > MAX_ANNOUNCEMENT {
        return Err("astral.ui.announce: text must be 1 to 1000 characters".into());
    }

    match platform(crate::host::platform_call::Call::Announce { text: &text }) {
        Platform::Missing => {
            Err("astral.ui.announce: announcements are unavailable on this build".into())
        }
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

const MIN_AUDIO_RATE: f64 = 0.5;
const MAX_AUDIO_RATE: f64 = 3.0;

pub fn media_set_audio_rate(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let rate = lua.to_number(1);

    if !(MIN_AUDIO_RATE..=MAX_AUDIO_RATE).contains(&rate) {
        return Err("astral.media.set_audio_rate: rate must be between 0.5 and 3".into());
    }

    let set = crate::host::switches::set_rate(&crate::host::identifier_of(lua), rate);

    flag(lua, set)
}

const DEFAULT_TEXT_SIZE: f64 = 16.0;
const DEFAULT_TEXT_WEIGHT: f64 = 400.0;
const MAX_MEASURED_TEXT: usize = 4096;

fn own_switch(lua: &mut Lua, switch: Switch, on: bool) -> bool {
    crate::host::switches::set(&crate::host::identifier_of(lua), switch, on)
}

pub fn ui_keep_awake(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Background)?;
    let on = lua.to_bool(1);
    let kept = own_switch(lua, Switch::KeepAwake, on);

    flag(lua, kept)
}

pub fn ui_privacy_screen(lua: &mut Lua) -> Outcome {
    let on = lua.to_bool(1);
    let set = own_switch(lua, Switch::PrivacyScreen, on);

    flag(lua, set)
}

pub fn device_silent_mode(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let silent = platform_flag(crate::host::platform_call::Call::SilentMode);

    flag(lua, silent)
}

pub fn ui_share(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::MediaOffer)?;
    let text = lua.check_text(1)?;
    let shared = platform_flag(crate::host::platform_call::Call::ShareText { text: &text });

    flag(lua, shared)
}

pub fn ui_text_width(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;

    if text.len() > MAX_MEASURED_TEXT {
        return Err("astral.ui.text_width: text is longer than 4096 bytes".into());
    }

    let number = |index| {
        let value = lua.to_number(index);
        (value.is_finite() && value > 0.0).then_some(value)
    };

    let size = number(2).unwrap_or(DEFAULT_TEXT_SIZE);
    let weight = number(3).unwrap_or(DEFAULT_TEXT_WEIGHT);

    match platform(crate::host::platform_call::Call::MeasureText {
        text: &text,
        size,
        weight,
    }) {
        Platform::Value(Value::Number(width)) => lua.push_number(width.as_f64().unwrap_or(0.0)),
        _ => lua.push_nil(),
    }

    Ok(1)
}

pub fn ui_screen(lua: &mut Lua) -> Outcome {
    match platform(crate::host::platform_call::Call::Screen) {
        Platform::Value(Value::Object(mut screen)) => {
            screen.insert(REDUCED_MOTION.to_owned(), json!(loops::reduced()));
            lua.push_json(&Value::Object(screen), 0);
        }
        _ => lua.push_nil(),
    }

    Ok(1)
}

pub fn background_keep_alive(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Background)?;
    let on = lua.to_bool(1);
    let kept = own_switch(lua, Switch::KeepAlive, on);

    flag(lua, kept)
}

pub fn background_hold(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Background)?;
    let plugin = crate::host::identifier_of(lua);

    match crate::host::background_holds::hold(&plugin) {
        Some(token) => lua.push_integer(token as i64),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn background_release(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Background)?;
    let token = lua.check_integer(1)?;
    let plugin = crate::host::identifier_of(lua);
    let success = lua.is_none_or_nil(2) || lua.to_bool(2);
    let released = u64::try_from(token).is_ok_and(|token| {
        crate::host::background_holds::release(&plugin, token)
            || crate::host::background_work::finish(lua, token, success)
    });

    flag(lua, released)
}

pub fn background_push_registered(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Background)?;
    let registered = platform_flag(crate::host::platform_call::Call::PushRegistered);

    flag(lua, registered)
}

pub(super) fn own_sound(lua: &Lua) -> Sound {
    let plugin = unsafe { &mut *crate::host::plugin_of(lua) };
    plugin.has_played = true;

    Sound {
        owner: plugin.identifier().to_owned(),
        id: crate::host::next_request(),
    }
}

fn started_sound(lua: &mut Lua, reply: &Platform, sound: &Sound) -> Outcome {
    let has_started = matches!(reply, Platform::Value(Value::Bool(true)));
    lua.push_bool(has_started);
    lua.push_integer(sound.id as i64);

    Ok(2)
}

/// Ends one of the plugin's sounds, spoken texts and scores, or all of them.
pub fn stop_sounds(plugin: &crate::host::Plugin, id: Option<u64>) {
    super::score::forget(plugin.identifier(), id);
    platform(crate::host::platform_call::Call::StopAudio {
        stop: &Stop {
            owner: plugin.identifier().to_owned(),
            id,
            fades: false,
        },
    });
}

pub fn audio_speak(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let text = lua.check_text(1)?;

    if text.is_empty() || text.len() > 4096 {
        return Err("astral.audio.speak: text is 1 to 4096 bytes".into());
    }

    let language = field_text(lua, 2, "language").unwrap_or_default();
    let rate = table_number(lua, 2, "rate").unwrap_or(0.5);

    if !rate.is_finite() || !(0.0..=1.0).contains(&rate) {
        return Err("astral.audio.speak: rate is 0 to 1".into());
    }

    if language.len() > 35 {
        return Err("astral.audio.speak: language is a BCP 47 tag".into());
    }

    let sound = own_sound(lua);

    if crate::host::sound_volume::get(&sound.owner) == 0.0 {
        return started_sound(lua, &Platform::Value(Value::Bool(false)), &sound);
    }

    match platform(crate::host::platform_call::Call::Speak {
        text: &text,
        language: &language,
        rate,
        sound: &sound,
    }) {
        Platform::Missing => Err("astral.audio.speak: speech is unavailable on this build".into()),
        reply => started_sound(lua, &reply, &sound),
    }
}

pub fn audio_stream(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let url = lua.check_text(1)?;

    if !url.starts_with("https://") || url.len() > 4096 {
        return Err("astral.audio.stream: url is an https URL".into());
    }

    super::private_text::check_media(lua, lua.marks_at(1), &url, "astral.audio.stream")?;

    let id = field_text(lua, 2, "id").unwrap_or_default();
    let title = field_text(lua, 2, "title").unwrap_or_default();
    let playing = crate::wire::playback::play(&url, &id, &title).is_ok();

    flag(lua, playing)
}

pub(super) fn plugin_sound_path(directory: &str, relative: &str) -> Option<String> {
    let requested = std::path::Path::new(relative);

    if relative.is_empty()
        || requested.is_absolute()
        || requested.components().any(|part| part.as_os_str() == "..")
    {
        return None;
    }

    let extension = requested.extension()?.to_str()?.to_ascii_lowercase();

    if !["mp3", "m4a", "wav", "caf", "aac"].contains(&extension.as_str()) {
        return None;
    }

    let full = std::path::Path::new(directory).join(requested);

    full.is_file().then(|| full.to_string_lossy().into_owned())
}

pub fn audio_play(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let file = lua.check_text(1)?;

    let Some(path) = plugin_sound_path(&directory(lua), &file) else {
        return Err(format!(
            "astral.audio.play: {file} is not an mp3, m4a, wav, caf or aac file in the plugin"
        ));
    };

    play_sound(lua, "astral.audio.play", &path)
}

/// The volume an addon gives in the table at `index`, before the user's own setting for the addon.
pub(super) fn asked_volume(lua: &mut Lua, index: c_int) -> Result<f64, String> {
    let volume = table_number(lua, index, "volume").unwrap_or(1.0);

    if (0.0..=1.0).contains(&volume) {
        Ok(volume)
    } else {
        Err("volume is 0 to 1".to_owned())
    }
}

/// Plays a file at the volume the plugin asks for, turned down as far as the user wants it.
pub(super) fn play_sound(lua: &mut Lua, name: &str, path: &str) -> Outcome {
    let volume = asked_volume(lua, 2).map_err(|problem| format!("{name}: {problem}"))?;
    let sound = own_sound(lua);
    let allowed = crate::host::sound_volume::get(&sound.owner);

    if allowed == 0.0 {
        return started_sound(lua, &Platform::Value(Value::Bool(false)), &sound);
    }

    match platform(crate::host::platform_call::Call::PlaySound {
        path,
        volume: volume * allowed,
        sound: &sound,
    }) {
        Platform::Missing => Err(format!("{name}: sound is unavailable on this build")),
        reply => started_sound(lua, &reply, &sound),
    }
}

pub fn audio_stop(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Audio)?;
    let id = lua.is_integer(1).then(|| lua.to_integer(1) as u64);
    stop_sounds(unsafe { &*crate::host::plugin_of(lua) }, id);

    Ok(0)
}

const MAX_NOTIFICATION_NAME: usize = 128;

static NOTIFICATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn notification_reply(lua: &mut Lua, channel: &str, message: &str) -> Result<Value, String> {
    if !lua.is_table(3) {
        return Ok(Value::Null);
    }

    lua.get_field(3, "reply");
    let asked = lua.is_table(-1);
    let mut field = |key: &str| field_text(lua, -1, key).unwrap_or_default();
    let labels = asked.then(|| (field("title"), field("placeholder"), field("send")));
    lua.set_top(-2);

    let Some((title, placeholder, send)) = labels else {
        return Ok(Value::Null);
    };

    if channel.is_empty() {
        return Err("astral.ui.notify: a reply needs channel_id".into());
    }

    if title.is_empty() || title.len() > 64 || placeholder.len() > 120 || send.len() > 64 {
        return Err("astral.ui.notify: reply labels are too long or the title is empty".into());
    }

    Ok(serde_json::json!({
        "plugin": identifier(lua),
        "channel_id": channel,
        "message_id": message,
        "title": title,
        "placeholder": placeholder,
        "send": send,
    }))
}

const NOTIFICATION_TITLE: usize = 120;
const NOTIFICATION_BODY: usize = 2048;
const SHORTENED: &str = "…";

fn notification_prefix(lua: &Lua) -> String {
    format!("{}/", identifier(lua))
}

fn notification_name(
    lua: &mut Lua,
    index: c_int,
    field: &str,
    caller: &str,
) -> Result<String, String> {
    let name = field_text(lua, index, field).unwrap_or_default();

    if super::ui::letters(name.as_bytes()) > MAX_NOTIFICATION_NAME {
        return Err(format!(
            "{caller}: {field} is at most {MAX_NOTIFICATION_NAME} characters"
        ));
    }

    if name.is_empty() {
        return Ok(name);
    }

    Ok(format!("{}{name}", notification_prefix(lua)))
}

fn unnamed_notification(lua: &Lua) -> String {
    let number = NOTIFICATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let started = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |elapsed| elapsed.as_millis());

    format!("{}{started}-{number}", notification_prefix(lua))
}

pub fn ui_dismiss_notifications(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNotifications)?;
    let id = notification_name(lua, 1, "id", "astral.ui.dismiss_notifications")?;
    let group = notification_name(lua, 1, "group", "astral.ui.dismiss_notifications")?;
    let prefix = notification_prefix(lua);

    let dismissed = platform_flag(crate::host::platform_call::Call::DismissNotifications {
        prefix: &prefix,
        id: &id,
        group: &group,
    });

    flag(lua, dismissed)
}

pub fn ui_notify(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNotifications)?;
    let (title, body) = (lua.check_text(1)?, lua.check_text(2)?);

    let title = graphemes::truncated(&title, NOTIFICATION_TITLE, SHORTENED);
    let body = graphemes::truncated(&body, NOTIFICATION_BODY, SHORTENED);
    let delay = table_number(lua, 3, "delay").unwrap_or(0.0);
    let channel = field_text(lua, 3, "channel_id").unwrap_or_default();
    let message = field_text(lua, 3, "message_id").unwrap_or_default();

    if (!channel.is_empty() && !snowflake_text(&channel))
        || (!message.is_empty() && (channel.is_empty() || !snowflake_text(&message)))
    {
        return Err("astral.ui.notify: channel_id and message_id must be Discord ids".into());
    }

    let link = if channel.is_empty() {
        String::new()
    } else {
        channel_link(&channel, &message)
    };

    if !delay.is_finite() || !(0.0..=604_800.0).contains(&delay) {
        return Err("astral.ui.notify: delay is 0 to 604800 seconds".into());
    }

    let image = field_text(lua, 3, "image").unwrap_or_default();

    if !image.is_empty() && (image.len() > 2048 || !image.starts_with("https://")) {
        return Err("astral.ui.notify: image must be an https URL".into());
    }

    let group = notification_name(lua, 3, "group", "astral.ui.notify")?;
    let mut identifier = notification_name(lua, 3, "id", "astral.ui.notify")?;

    if identifier.is_empty() {
        identifier = unnamed_notification(lua);
    }

    let reply = notification_reply(lua, &channel, &message)?;

    match platform(crate::host::platform_call::Call::Notify {
        identifier: &identifier,
        title: &title,
        body: &body,
        delay,
        link: &link,
        reply: &reply,
        group: &group,
        image: &image,
    }) {
        Platform::Missing => {
            Err("astral.ui.notify: notifications are unavailable on this build".into())
        }
        reply => flag(lua, matches!(reply, Platform::Value(Value::Bool(true)))),
    }
}

pub fn ui_open_channel(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;
    let channel = lua.check_text(1)?;
    let message = optional_text(lua, 2).unwrap_or_default();

    if !snowflake_text(&channel) {
        return Err(format!(
            "astral.ui.open_channel: '{channel}' is not a channel id"
        ));
    }

    if !message.is_empty() && !snowflake_text(&message) {
        return Err(format!(
            "astral.ui.open_channel: '{message}' is not a message id"
        ));
    }

    let opened = platform_flag(crate::host::platform_call::Call::OpenUrl {
        url: &channel_link(&channel, &message),
    });

    flag(lua, opened)
}

const SETTINGS_LINK: &str = "discord://-/settings";
const MAX_SETTINGS_PAGE: usize = 64;

fn settings_page(page: &str) -> bool {
    !page.is_empty()
        && page.len() <= MAX_SETTINGS_PAGE
        && page.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_:".contains(&byte)
        })
}

pub fn settings_link(page: &str) -> String {
    if page.is_empty() {
        SETTINGS_LINK.to_owned()
    } else {
        format!("{SETTINGS_LINK}/{page}")
    }
}

pub fn ui_open_settings(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;
    let page = optional_text(lua, 1).unwrap_or_default();

    if !page.is_empty() && !settings_page(&page) {
        return Err(format!(
            "astral.ui.open_settings: '{page}' is not a settings page"
        ));
    }

    let opened = platform_flag(crate::host::platform_call::Call::OpenUrl {
        url: &settings_link(&page),
    });

    flag(lua, opened)
}

pub(crate) fn message_id(lua: &Lua, index: c_int) -> Result<u64, String> {
    let text = lua.check_text(index)?;
    let digits = text.trim_start().trim_start_matches('+');

    match digits.parse::<u64>() {
        Ok(parsed) if parsed != 0 => Ok(parsed),
        _ => Err(format!("astral.messages: '{text}' is not a message id")),
    }
}

pub fn ui_scroll_to(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;
    let message = message_id(lua, 1)?;
    let mut animated = true;

    if lua.is_table(2) {
        lua.get_field(2, "animated");

        if lua.kind(-1) != lua::Type::Nil {
            animated = lua.to_bool(-1);
        }

        lua.pop(1);
    }

    let align = field_text(lua, 2, "align")
        .as_deref()
        .and_then(ScrollAlign::parse)
        .unwrap_or(ScrollAlign::Visible)
        .value();

    let scrolled = platform_flag(crate::host::platform_call::Call::ScrollToMessage {
        message,
        animated,
        align,
    });

    flag(lua, scrolled)
}

pub fn ui_focus_composer(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;
    let kind = lua.kind(1);
    let focus = kind == lua::Type::Nil || kind == lua::Type::None || lua.to_bool(1);
    let focused = platform_flag(crate::host::platform_call::Call::FocusComposer { focus });

    flag(lua, focused)
}

pub fn ui_dismiss(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;
    let dismissed = platform_flag(crate::host::platform_call::Call::DismissSheets);

    flag(lua, dismissed)
}

pub fn ui_picture_in_picture(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiNavigate)?;

    let size = if lua.is_table(1) {
        let mut read = |field: &str| {
            lua.get_field(1, field);

            let value = if lua.is_number(-1) {
                lua.to_number(-1)
            } else {
                0.0
            };

            lua.pop(1);
            value.clamp(0.0, 100_000.0).round() as u64
        };

        (read("width"), read("height"))
    } else {
        (0, 0)
    };

    let shown = platform_flag(crate::host::platform_call::Call::PictureInPicture {
        width: size.0,
        height: size.1,
    });

    flag(lua, shown)
}

const COMPOSER_TEXT: usize = 10_000;

pub fn ui_insert_text(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiComposer)?;
    let text = lua.check_text(1)?;
    let replace = lua.table_flag(2, "replace");

    if (text.is_empty() && !replace) || text.encode_utf16().count() > COMPOSER_TEXT {
        return Err("astral.ui.insert_text: text is 1 to 10000 characters".into());
    }

    let inserted = platform_flag(crate::host::platform_call::Call::InsertComposerText {
        text: &text,
        replace,
    });

    flag(lua, inserted)
}

pub fn ui_composer_text(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiComposer)?;
    lua.push_bytes(&crate::wire::composer::text());

    Ok(1)
}

pub fn ui_composer_channel(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiComposer)?;

    match crate::wire::composer::channel() {
        0 => lua.push_nil(),
        channel => lua.push_str(&channel.to_string()),
    }

    Ok(1)
}

pub fn ui_composer_replying(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiComposer)?;

    flag(lua, crate::wire::composer::replying())
}

pub fn ui_can_send_staged(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::UiComposer)?;

    flag(lua, crate::wire::composer::can_send_staged())
}

fn refresh_id(lua: &mut Lua, target: c_int, field: &str) -> Result<BTreeSet<u64>, String> {
    field_text(lua, target, field)
        .map(|id| {
            Some(&id)
                .filter(|id| snowflake_text(id))
                .and_then(|id| id.parse().ok())
                .ok_or_else(|| format!("astral.ui.refresh: {field} must be an ID"))
        })
        .transpose()
        .map(BTreeSet::from_iter)
}

fn refresh_elements(lua: &mut Lua, target: c_int) -> Result<BTreeSet<Vec<u8>>, String> {
    const NAMELESS: &str = "astral.ui.refresh: element must name an identifier or a list of them";

    if !lua.is_table(target) {
        return Ok(BTreeSet::new());
    }

    lua.get_field(target, "element");
    let mut elements = Vec::new();

    if lua.is_table(-1) {
        for index in 1..=lua.raw_len(-1) {
            lua.raw_get_index(-1, i64::try_from(index).unwrap_or_default());
            elements.push(optional_text(lua, -1));
            lua.pop(1);
        }
    } else if lua.kind(-1) != lua::Type::Nil {
        elements.push(optional_text(lua, -1));
    }

    lua.pop(1);

    elements
        .into_iter()
        .map(|element| {
            element
                .filter(|element| !element.is_empty())
                .map(String::into_bytes)
                .ok_or_else(|| NAMELESS.to_owned())
        })
        .collect()
}

fn refresh_scope(lua: &mut Lua, target: c_int) -> Result<Scope, String> {
    Ok(Scope {
        elements: refresh_elements(lua, target)?,
        messages: refresh_id(lua, target, "message")?,
        users: refresh_id(lua, target, "user")?,
        channels: refresh_id(lua, target, "channel")?,
    })
}

pub fn ui_refresh(lua: &mut Lua) -> Outcome {
    let scope = refresh_scope(lua, 1)?;

    if scope != Scope::default() {
        crate::host::redraw_parts(scope);

        return Ok(0);
    }

    if unsafe { crate::host::plugin_of(lua).as_ref() }
        .is_some_and(crate::host::Plugin::rewrites_message_text)
    {
        crate::wire::message_text::astral_wire_invalidate_transforms();
    }

    crate::host::drawing::outdate_answers();
    platform(crate::host::platform_call::Call::RefreshDecorations);

    Ok(0)
}

pub fn ui_refresh_when_loaded(lua: &mut Lua) -> Outcome {
    let id = |text: String, name: &str| {
        Some(text)
            .filter(|text| snowflake_text(text))
            .ok_or_else(|| format!("astral.ui.refresh_when_loaded: {name} must be an ID"))
    };
    let channel = id(lua.check_text(1)?, "channel_id")?;
    let message = id(lua.check_text(2)?, "message_id")?;
    crate::host::unloaded::refresh_when_loaded(&channel, message.parse().unwrap_or_default());

    Ok(0)
}

pub fn diagnostics_environment(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Diagnostics)?;

    let mut environment = match platform(crate::host::platform_call::Call::Environment) {
        Platform::Value(value @ Value::Object(_)) => value,
        _ => serde_json::json!({}),
    };

    environment["plugin_list"] = crate::host::plugin_list();
    lua.push_json(&environment, 0);

    Ok(1)
}

pub fn diagnostics_archive(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.diagnostics.archive")?;

    match crate::runtime::runtime().and_then(|runtime| runtime.diagnostics_archive()) {
        Some(zip) => lua.push_bytes(&zip),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn diagnostics_pack(lua: &mut Lua) -> Outcome {
    lua.require_internal("astral.diagnostics.pack")?;
    let text = lua.check_text(1)?;
    lua.push_str(&super::debug_alt::pack(&text));

    Ok(1)
}

pub fn image_measure(lua: &mut Lua) -> Outcome {
    let text = lua.check_text(1)?;
    let size = lua.to_number(2);

    if !(1.0..=200.0).contains(&size) {
        return Err("astral.image.measure: size is 1 to 200".into());
    }

    let weight = optional_text(lua, 3)
        .and_then(|weight| crate::enums::FontWeight::parse(&weight))
        .unwrap_or(crate::enums::FontWeight::Regular);
    let mono = lua.to_bool(4);
    let width = crate::render::image::measure(&text, size as f32, weight, mono);
    lua.push_number(f64::from(width));

    Ok(1)
}

pub fn code_highlight(lua: &mut Lua) -> Outcome {
    let code = lua.check_bytes(1)?.to_vec();
    let language = optional_text(lua, 2).unwrap_or_default();
    let theme = optional_text(lua, 3).unwrap_or_else(|| "{}".into());
    let result = crate::support::bridge::take(unsafe {
        crate::render::highlight::astral_code_highlight(
            code.as_ptr().cast(),
            code.len(),
            language.as_ptr().cast(),
            language.len(),
            theme.as_ptr().cast(),
            theme.len(),
        )
    });
    let value: Value = serde_json::from_slice(&result).unwrap_or(Value::Null);
    lua.push_json(&value, 0);

    Ok(1)
}

pub fn base64_encode(lua: &mut Lua) -> Outcome {
    let bytes = lua.check_bytes(1)?;

    if bytes.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.base64.encode: input exceeds 2 MB".into());
    }

    let encoded = super::install::encode_base64(bytes);
    lua.push_str(&encoded);

    Ok(1)
}

pub fn base64_decode(lua: &mut Lua) -> Outcome {
    let bytes = lua.check_bytes(1)?;

    if bytes.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.base64.decode: input exceeds 2 MB".into());
    }

    let decoded = core::str::from_utf8(bytes)
        .ok()
        .and_then(super::install::decode_base64);

    match decoded {
        Some(decoded) => lua.push_bytes(&decoded),
        None => lua.push_nil(),
    }

    Ok(1)
}

pub fn protobuf_set_bool_path(lua: &mut Lua) -> Outcome {
    if lua.check_bytes(1)?.len() > super::MEMORY_LIMIT / 4 {
        return Err("astral.protobuf.set_bool_path: input exceeds 2 MB".into());
    }

    lua.check_type(2, lua::Type::Table)?;
    let count = lua.len(2);

    if !(1..=16).contains(&count) {
        return Err("astral.protobuf.set_bool_path: path must contain 1 to 16 fields".into());
    }

    let mut path = Vec::with_capacity(count as usize);

    for index in 1..=count {
        lua.raw_get_index(2, index);

        if !lua.is_integer(-1) {
            lua.pop(1);
            return Err("astral.protobuf.set_bool_path: field numbers must be integers".into());
        }

        let field = lua.to_integer(-1);
        lua.pop(1);

        if !(1..=((1 << 29) - 1)).contains(&field) {
            return Err("astral.protobuf.set_bool_path: field number is out of range".into());
        }

        path.push(field as u32);
    }

    let create = lua.is_table(3) && {
        lua.get_field(3, "create");
        let create = lua.to_bool(-1);
        lua.pop(1);
        create
    };

    let bytes = lua.check_bytes(1)?;

    let updated = if create {
        crate::protobuf::set_bool_path_created(bytes, &path)
    } else {
        crate::protobuf::set_bool_path_bytes(bytes, &path)
    };

    match updated {
        Some((updated, changed, found)) => {
            lua.push_bytes(&updated);
            lua.push_bool(changed);
            lua.push_bool(found);
        }
        None => {
            lua.push_nil();
            lua.push_bool(false);
            lua.push_bool(false);
        }
    }

    Ok(3)
}
