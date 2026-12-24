use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use super::api::Outcome;
use super::platform;
use crate::handle::Lua;
use crate::plugins::capability::Capability;

pub const MAX_PER_PLUGIN: usize = 4;
pub const LINK_PREFIX: &str = "discord://-/astral/intent/";
const MAX_PENDING: usize = 8;
const MAX_TEXT: usize = 64;

struct Intent {
    key: String,
    plugin: String,
    title: String,
    subtitle: String,
    icon: String,
    request: u64,
}

pub struct BuiltIn {
    pub key: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub icon: &'static str,
    pub suggested: bool,
}

static INTENTS: Mutex<Vec<Intent>> = Mutex::new(Vec::new());
static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());
static BUILT_IN: Mutex<Vec<Value>> = Mutex::new(Vec::new());

pub fn link(key: &str) -> String {
    format!("{LINK_PREFIX}{key}")
}

pub fn key_of(url: &str) -> Option<&str> {
    url.strip_prefix(LINK_PREFIX)
        .map(|rest| rest.split(['?', '#']).next().unwrap_or_default())
        .filter(|key| key.contains('/'))
}

fn entry(key: &str, title: &str, subtitle: &str, icon: &str, suggested: bool) -> Value {
    json!({
        "key": key,
        "title": title,
        "subtitle": subtitle,
        "icon": icon,
        "url": link(key),
        "suggested": suggested,
    })
}

fn listed(intents: &[Intent]) -> Value {
    let mut entries = BUILT_IN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    entries.extend(intents.iter().map(|intent| {
        entry(
            &intent.key,
            &intent.title,
            &intent.subtitle,
            &intent.icon,
            true,
        )
    }));

    Value::Array(entries)
}

pub fn publish_built_in(shortcuts: &[BuiltIn]) {
    *BUILT_IN.lock().unwrap_or_else(PoisonError::into_inner) = shortcuts
        .iter()
        .map(|shortcut| {
            entry(
                shortcut.key,
                shortcut.title,
                shortcut.subtitle,
                shortcut.icon,
                shortcut.suggested,
            )
        })
        .collect();
    publish(&INTENTS.lock().unwrap_or_else(PoisonError::into_inner));
}

fn publish(intents: &[Intent]) {
    let _ = platform(crate::host::platform_call::Call::SetIntents {
        intents: &listed(intents).to_string(),
    });
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn text_field(fields: &Value, name: &str) -> Result<String, String> {
    let text = fields[name].as_str().unwrap_or_default();

    if text.chars().count() > MAX_TEXT {
        return Err(format!(
            "astral.intents.register: {name} is at most {MAX_TEXT} characters"
        ));
    }

    Ok(text.to_owned())
}

fn table_texts(lua: &mut Lua, names: &[&str]) -> Value {
    let mut fields = serde_json::Map::new();

    for name in names {
        lua.get_field(1, name);

        if let Some(text) = lua.is_string(-1).then(|| lua.text(-1)).flatten() {
            fields.insert((*name).to_owned(), Value::String(text));
        }

        lua.pop(1);
    }

    Value::Object(fields)
}

fn deliver(request: u64, key: &str) {
    let event = json!({ "id": key.split_once('/').map_or(key, |(_, id)| id) });
    let plugin = key.split_once('/').map_or(key, |(plugin, _)| plugin);
    crate::support::executor::spawn_in_order(format!("intent/{plugin}"), move || {
        super::socket_event(request, &event, false);
    });
}

pub fn invoke(key: &str) {
    let request = INTENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|intent| intent.key == key)
        .map(|intent| intent.request);

    match request {
        Some(request) => deliver(request, key),
        None => {
            let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);

            if pending.len() < MAX_PENDING && !pending.iter().any(|held| held == key) {
                pending.push(key.to_owned());
            }
        }
    }
}

fn take_pending(key: &str) -> bool {
    let mut pending = PENDING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = pending.len();
    pending.retain(|held| held != key);

    pending.len() != before
}

pub fn register(lua: &mut Lua) -> Outcome {
    lua.require_permission(Capability::Intents)?;
    lua.check_type(1, crate::api::Type::Table)?;
    let fields = table_texts(lua, &["id", "title", "subtitle", "icon"]);
    lua.get_field(1, "run");
    let has_run = lua.is_function(-1);

    if !has_run {
        lua.pop(1);
        return Err("astral.intents.register: run is a function".into());
    }

    let id = fields["id"].as_str().unwrap_or_default().to_owned();

    if !valid_id(&id) {
        lua.pop(1);
        return Err("astral.intents.register: id is 1 to 48 letters, digits, - or _".into());
    }

    let (title, subtitle, icon) = match (
        text_field(&fields, "title"),
        text_field(&fields, "subtitle"),
        text_field(&fields, "icon"),
    ) {
        (Ok(title), Ok(subtitle), Ok(icon)) if !title.is_empty() => (title, subtitle, icon),
        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
            lua.pop(1);
            return Err(error);
        }
        _ => {
            lua.pop(1);
            return Err("astral.intents.register: title is required".into());
        }
    };

    let plugin = super::identifier_of(lua);
    let key = format!("{plugin}/{id}");
    let mut intents = INTENTS.lock().unwrap_or_else(PoisonError::into_inner);
    let replaced = intents.iter().position(|intent| intent.key == key);

    if replaced.is_none()
        && intents
            .iter()
            .filter(|intent| intent.plugin == plugin)
            .count()
            >= MAX_PER_PLUGIN
    {
        drop(intents);
        lua.pop(1);
        return Err(format!(
            "astral.intents.register: at most {MAX_PER_PLUGIN} intents per plugin"
        ));
    }

    let request = super::start_callback(lua, -1);
    lua.pop(1);

    if let Some(index) = replaced {
        let old = intents.remove(index);
        super::release_callback(lua, old.request);
    }

    intents.push(Intent {
        key: key.clone(),
        plugin,
        title,
        subtitle,
        icon,
        request,
    });
    publish(&intents);
    drop(intents);

    if take_pending(&key) {
        deliver(request, &key);
    }

    lua.push_str(&link(&key));

    Ok(1)
}

pub fn unregister(lua: &mut Lua) -> Outcome {
    let id = lua.check_text(1)?;
    let key = format!("{}/{id}", super::identifier_of(lua));
    let mut intents = INTENTS.lock().unwrap_or_else(PoisonError::into_inner);

    let Some(index) = intents.iter().position(|intent| intent.key == key) else {
        lua.push_bool(false);
        return Ok(1);
    };

    let removed = intents.remove(index);
    publish(&intents);
    drop(intents);
    super::release_callback(lua, removed.request);
    lua.push_bool(true);

    Ok(1)
}

pub fn forget_plugin(plugin: &str) {
    let mut intents = INTENTS.lock().unwrap_or_else(PoisonError::into_inner);
    let before = intents.len();
    intents.retain(|intent| intent.plugin != plugin);

    if intents.len() != before {
        publish(&intents);
    }
}
