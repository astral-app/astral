use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::{Map, Value};

const PROFILE_FIELDS: [&str; 8] = [
    "username",
    "primary_guild",
    "clan",
    "avatar",
    "avatar_decoration_data",
    "collectibles",
    "display_name_styles",
    "global_name",
];

const MAX_DEPTH: usize = 8;
const STORE_FILE: &str = "identity.toml";
const CLEARED: &str = "cleared";
const ID: &str = "id";

struct Identity {
    id: String,
    tags: Map<String, Value>,
}

static CURRENT: Mutex<Option<Identity>> = Mutex::new(None);
static STORE: OnceLock<PathBuf> = OnceLock::new();

fn current() -> std::sync::MutexGuard<'static, Option<Identity>> {
    CURRENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn tags_of(user: &Map<String, Value>) -> Map<String, Value> {
    PROFILE_FIELDS
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), user.get(*field)?.clone())))
        .collect()
}

fn identity_of(user: &Value) -> Option<Identity> {
    let user = user.as_object()?;
    let id = user.get("id").and_then(Value::as_str)?;

    Some(Identity {
        id: id.to_owned(),
        tags: tags_of(user),
    })
}

fn to_toml(value: &Value) -> Option<toml::Value> {
    match value {
        Value::Null => None,
        Value::Bool(flag) => Some(toml::Value::Boolean(*flag)),
        Value::Number(number) => number
            .as_i64()
            .map(toml::Value::Integer)
            .or_else(|| number.as_f64().map(toml::Value::Float)),
        Value::String(text) => Some(toml::Value::String(text.clone())),
        Value::Array(items) => Some(toml::Value::Array(
            items.iter().filter_map(to_toml).collect(),
        )),
        Value::Object(fields) => Some(toml::Value::Table(
            fields
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), to_toml(value)?)))
                .collect(),
        )),
    }
}

fn to_json(value: toml::Value) -> Value {
    match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => Value::from(number),
        toml::Value::Float(number) => Value::from(number),
        toml::Value::Boolean(flag) => Value::Bool(flag),
        toml::Value::Datetime(moment) => Value::String(moment.to_string()),
        toml::Value::Array(items) => Value::Array(items.into_iter().map(to_json).collect()),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| (key, to_json(value)))
                .collect(),
        ),
    }
}

pub fn encode(id: &str, tags: &Map<String, Value>) -> String {
    let mut table = toml::Table::new();
    table.insert(ID.to_owned(), toml::Value::String(id.to_owned()));
    let cleared: Vec<toml::Value> = tags
        .iter()
        .filter(|(_, value)| value.is_null())
        .map(|(key, _)| toml::Value::String(key.clone()))
        .collect();

    if !cleared.is_empty() {
        table.insert(CLEARED.to_owned(), toml::Value::Array(cleared));
    }

    for (key, value) in tags {
        if let Some(converted) = to_toml(value) {
            table.insert(key.clone(), converted);
        }
    }

    toml::to_string(&table).unwrap_or_default()
}

pub fn decode(text: &str) -> Option<Value> {
    let mut table: toml::Table = toml::from_str(text).ok()?;
    let cleared = table.remove(CLEARED);
    let mut user: Map<String, Value> = table
        .into_iter()
        .map(|(key, value)| (key, to_json(value)))
        .collect();

    for field in cleared
        .iter()
        .filter_map(toml::Value::as_array)
        .flatten()
        .filter_map(toml::Value::as_str)
    {
        user.insert(field.to_owned(), Value::Null);
    }

    Some(Value::Object(user))
}

fn persist(identity: &Identity) {
    let Some(path) = STORE.get() else { return };
    let staged = path.with_extension("toml.tmp");
    let written = std::fs::write(&staged, encode(&identity.id, &identity.tags))
        .and_then(|()| std::fs::rename(&staged, path));

    if let Err(error) = written {
        astral_support::log::write_host(&format!(
            "Failed to store the current user identity {}: {error}",
            identity.id
        ));
    }
}

pub fn configure(state_directory: &Path) {
    let path = state_directory.join(STORE_FILE);
    let stored = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| decode(&text))
        .and_then(|user| identity_of(&user));
    let _ = STORE.set(path);
    let mut guard = current();

    if guard.is_none() {
        *guard = stored;
    }
}

pub fn remember_current_user(user: &Value) {
    let Some(identity) = identity_of(user) else {
        return;
    };

    persist(&identity);
    *current() = Some(identity);
}

pub fn update_current_user(user: &Value) {
    let Some(user) = user.as_object() else { return };
    let mut guard = current();

    let Some(identity) = guard.as_mut() else {
        return;
    };

    if user.get("id").and_then(Value::as_str) != Some(identity.id.as_str()) {
        return;
    }

    let mut changed = false;

    for field in PROFILE_FIELDS {
        if let Some(value) = user.get(field)
            && identity.tags.get(field) != Some(value)
        {
            identity.tags.insert(field.to_owned(), value.clone());
            changed = true;
        }
    }

    if changed {
        persist(identity);
    }
}

fn refresh_author(author: &mut Map<String, Value>, identity: &Identity) -> bool {
    if author.get("id").and_then(Value::as_str) != Some(identity.id.as_str()) {
        return false;
    }

    let mut changed = false;

    for (field, value) in &identity.tags {
        if author.get(field).is_some_and(|stale| stale != value) {
            author.insert(field.clone(), value.clone());
            changed = true;
        }
    }

    changed
}

fn refresh_value(value: &mut Value, identity: &Identity, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }

    match value {
        Value::Array(items) => {
            let mut changed = false;

            for item in items {
                changed |= refresh_value(item, identity, depth + 1);
            }

            changed
        }
        Value::Object(object) => {
            let mut changed = object
                .get_mut("author")
                .and_then(Value::as_object_mut)
                .is_some_and(|author| refresh_author(author, identity));

            for (key, child) in object.iter_mut() {
                if key != "author" && (child.is_array() || child.is_object()) {
                    changed |= refresh_value(child, identity, depth + 1);
                }
            }

            changed
        }
        _ => false,
    }
}

pub fn refresh_own_snapshots(data: &mut Value) -> bool {
    let guard = current();

    let Some(identity) = guard.as_ref() else {
        return false;
    };

    refresh_value(data, identity, 0)
}

pub fn appears_in(message: &[u8]) -> bool {
    current()
        .as_ref()
        .is_some_and(|identity| astral_support::bytes::contains(message, identity.id.as_bytes()))
}

pub fn known() -> bool {
    current().is_some()
}
