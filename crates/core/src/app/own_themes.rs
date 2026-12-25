use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use astral_sync_format::{MAX_THEME_BYTES, Themes, is_own_theme, is_portable_theme};

use super::state::App;
use super::{theme, theme_picture, theme_schedule};
use crate::support::base64::{decode_base64, encode_base64};
use crate::support::files;

pub const LINK_PREFIX: &str = "astral://theme?data=";
pub const MAX_LINK: usize = 16 * 1024;
pub const MAX_NAME: usize = 64;
const FIRST_ID: &str = "custom";
const NEW_VERSION: &str = "0.0.1";
const LISTING_ONLY: [&str; 3] = ["path", "bundled", "bundle"];
const LEFT_BEHIND: [&str; 2] = ["description", "authors"];

const SHARED_FIELDS: [&str; 11] = [
    "name",
    "description",
    "colors",
    "background",
    "radius",
    "font",
    "tint",
    "tokens",
    "elements",
    "living",
    "glass",
];

pub fn text<'a>(theme: &'a Value, key: &str) -> &'a str {
    theme.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn without(mut theme: Value, keys: &[&str]) -> Value {
    if let Some(fields) = theme.as_object_mut() {
        for key in keys {
            fields.remove(*key);
        }
    }

    theme
}

pub fn stripped(theme: Value) -> Value {
    without(theme, &LISTING_ONLY)
}

pub fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_NAME)
        .collect();

    cleaned.trim().to_owned()
}

pub fn free_id(taken: &BTreeSet<String>) -> String {
    std::iter::once(FIRST_ID.to_owned())
        .chain((2..).map(|number| format!("{FIRST_ID}-{number}")))
        .find(|id| !taken.contains(id))
        .unwrap_or_default()
}

pub fn free_name(name: &str, taken: &BTreeSet<String>) -> String {
    std::iter::once(name.to_owned())
        .chain((2..).map(|number| format!("{name} {number}")))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or_default()
}

fn every(themes: &[Value], key: &str) -> BTreeSet<String> {
    themes
        .iter()
        .map(|theme| text(theme, key).to_owned())
        .collect()
}

/// Makes a theme of the user's own out of another one, under an id and a name no theme has.
pub fn copied(theme: Value, themes: &[Value], name: &str) -> Value {
    let mut copy = without(stripped(theme), &LEFT_BEHIND);
    copy["id"] = json!(free_id(&every(themes, "id")));
    copy["name"] = json!(free_name(&clean_name(name), &every(themes, "name")));
    copy["version"] = json!(NEW_VERSION);

    if !copy["colors"].is_object() {
        copy["colors"] = json!({});
    }

    copy
}

pub fn installed(current: &App) -> Vec<Value> {
    match theme::list(current) {
        Value::Array(themes) => themes,
        _ => Vec::new(),
    }
}

pub fn listed(current: &App, identifier: &str) -> Option<Value> {
    installed(current)
        .into_iter()
        .find(|theme| text(theme, "id") == identifier)
}

/// The themes made or imported on this phone, which no catalog can bring back.
pub fn own(themes: Vec<Value>) -> Themes {
    themes
        .into_iter()
        .filter(|theme| theme.get("bundled").and_then(Value::as_bool) != Some(true))
        .filter(|theme| is_own_theme(text(theme, "id")))
        .map(|theme| (text(&theme, "id").to_owned(), stripped(theme)))
        .collect()
}

pub fn all(current: &App) -> Themes {
    own(installed(current))
}

fn path(current: &App, identifier: &str) -> PathBuf {
    PathBuf::from(&current.state)
        .join("themes")
        .join(format!("{identifier}.toml"))
}

pub fn save(current: &App, theme: &Value) -> bool {
    let identifier = text(theme, "id");

    is_own_theme(identifier) && files::write_toml(&path(current, identifier), theme)
}

pub fn apply(current: &App, identifier: &str) {
    theme::apply(current, identifier);
    theme_schedule::remember(current, identifier);
    super::refresh_settings();
}

pub fn save_and_apply(current: &App, theme: &Value) -> bool {
    if !save(current, theme) {
        return false;
    }

    apply(current, text(theme, "id"));
    theme_picture::forget_unused(current);
    super::cloud::local_changed();
    true
}

pub fn receive(current: &App, identifier: &str, theme: Option<&Value>) -> bool {
    match theme {
        Some(theme) => {
            let saved = is_portable_theme(identifier, theme) && save(current, theme);

            if saved && theme::active(current) == identifier {
                theme::apply(current, identifier);
                super::refresh_settings();
            }

            saved
        }
        None => remove(current, identifier),
    }
}

fn remove(current: &App, identifier: &str) -> bool {
    if !is_own_theme(identifier) {
        return false;
    }

    let file = path(current, identifier);
    let gone = !file.exists() || files::remove(&file);

    if gone {
        theme_schedule::forget(current, identifier);

        if theme::active(current) == identifier {
            theme::apply(current, theme::DEFAULT_THEME);
            super::refresh_settings();
        }
    }

    gone
}

pub fn delete(current: &App, identifier: &str) -> bool {
    if !remove(current, identifier) {
        return false;
    }

    theme_picture::forget_unused(current);
    super::cloud::addon_uninstalled("themes", identifier);
    super::cloud::local_changed();
    super::refresh_settings();
    true
}

fn shared_fields(theme: &Value) -> Map<String, Value> {
    SHARED_FIELDS
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), theme.get(*key)?.clone())))
        .collect()
}

/// A theme's link, however long it is.
pub fn full_link(theme: &Value) -> Option<String> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    encoder
        .write_all(
            theme_picture::without_picture(Value::Object(shared_fields(theme)))
                .to_string()
                .as_bytes(),
        )
        .ok()?;
    let packed = encode_base64(&encoder.finish().ok()?)
        .replace('+', "-")
        .replace('/', "_");

    Some(format!("{LINK_PREFIX}{}", packed.trim_end_matches('=')))
}

pub fn link(theme: &Value) -> Option<String> {
    full_link(theme).filter(|link| link.len() <= MAX_LINK)
}

/// Reads a shared theme. It keeps only what a theme draws with, never the sender's id.
pub fn parse_link(url: &str) -> Option<Value> {
    (url.len() <= LINK_PREFIX.len() + MAX_LINK)
        .then(|| parse_full_link(url))
        .flatten()
}

pub fn parse_full_link(url: &str) -> Option<Value> {
    let packed = url.strip_prefix(LINK_PREFIX)?;

    let packed = decode_base64(packed.split(['#', '&']).next()?)?;
    let mut contents = Vec::new();
    flate2::read::ZlibDecoder::new(packed.as_slice())
        .take(MAX_THEME_BYTES as u64 + 1)
        .read_to_end(&mut contents)
        .ok()?;

    if contents.len() > MAX_THEME_BYTES {
        return None;
    }

    let mut theme = Value::Object(shared_fields(&serde_json::from_slice(&contents).ok()?));
    let name = clean_name(text(&theme, "name"));

    if name.is_empty() || !theme.get("colors").is_some_and(Value::is_object) {
        return None;
    }

    theme["name"] = json!(name);
    Some(theme)
}

/// Every address a theme loads something from.
pub fn addresses(theme: &Value) -> Vec<String> {
    match theme {
        Value::String(text) if text.starts_with("http") => vec![text.clone()],
        Value::Array(items) => items.iter().flat_map(addresses).collect(),
        Value::Object(fields) => fields.values().flat_map(addresses).collect(),
        _ => Vec::new(),
    }
}
