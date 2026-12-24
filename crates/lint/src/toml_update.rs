use serde::Deserialize;
use toml::Value;
use toml_edit::{Array, DocumentMut, Item, TableLike, value};

const THEIRS: [&str; 2] = ["id", "authors"];

#[derive(Debug, Deserialize)]
pub struct ManifestChange {
    pub manifest: String,
    pub name: Option<String>,
    pub min_api_version: String,
    pub permissions: Vec<String>,
}

fn editable(text: &str) -> Result<DocumentMut, String> {
    text.parse()
        .map_err(|error: toml_edit::TomlError| error.to_string().trim().to_owned())
}

fn read(text: &str) -> Result<Value, String> {
    text.parse()
        .map(Value::Table)
        .map_err(|error: toml::de::Error| error.to_string().trim().to_owned())
}

fn number(value: &Value) -> Option<f64> {
    match value {
        #[expect(clippy::cast_precision_loss, reason = "a theme's numbers are small")]
        Value::Integer(number) => Some(*number as f64),
        Value::Float(number) => Some(*number),
        _ => None,
    }
}

fn same(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Table(left), Value::Table(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| same(value, other)))
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| same(left, right))
        }
        _ => left == right || number(left).is_some_and(|left| number(right) == Some(left)),
    }
}

fn put(table: &mut dyn TableLike, key: &str, mut item: Item) {
    if let (Some(old), Some(new)) = (table.get(key).and_then(Item::as_value), item.as_value_mut()) {
        *new.decor_mut() = old.decor().clone();
    }

    match table.get_mut(key) {
        Some(old) => *old = item,
        None => {
            table.insert(key, item);
        }
    }
}

fn update(table: &mut dyn TableLike, theirs: &Value, ours: &Value, written: &dyn TableLike) {
    let (Some(theirs), Some(ours)) = (theirs.as_table(), ours.as_table()) else {
        return;
    };

    for key in theirs.keys().filter(|key| !ours.contains_key(*key)) {
        table.remove(key);
    }

    for (key, new) in ours {
        let Some(item) = written.get(key) else {
            continue;
        };

        let old = theirs.get(key);

        if old.is_some_and(|old| same(old, new)) {
            continue;
        }

        let inside = table.get_mut(key).and_then(Item::as_table_like_mut);

        if let (Some(old), Some(inside), Some(written)) = (old, inside, item.as_table_like()) {
            update(inside, old, new, written);
        } else {
            put(table, key, item.clone());
        }
    }
}

fn keep_theirs(ours: &mut DocumentMut, theirs: &DocumentMut) {
    for key in THEIRS {
        if let Some(item) = theirs.get(key) {
            ours.insert(key, item.clone());
        }
    }
}

/// A theme's file with only the values that differ from the studio's copy changed; its id, authors,
/// comments and layout stay.
pub fn theme(theirs: &str, ours: &str) -> Result<String, String> {
    let mut document = editable(theirs)?;
    let mut written = editable(ours)?;

    keep_theirs(&mut written, &document);
    update(
        document.as_table_mut(),
        &read(theirs)?,
        &read(&written.to_string())?,
        written.as_table(),
    );

    Ok(document.to_string())
}

fn version(text: &str) -> Vec<u32> {
    text.split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

fn add_permissions(document: &mut DocumentMut, needed: &[String]) {
    let listed = document
        .entry("permissions")
        .or_insert_with(|| value(Array::new()));

    let Some(listed) = listed.as_array_mut() else {
        return;
    };

    for permission in needed {
        if !listed
            .iter()
            .any(|known| known.as_str() == Some(permission))
        {
            listed.push(permission);
        }
    }
}

/// A plugin's manifest with only what its code changed: the permissions and API version it now needs,
/// and a new name.
pub fn manifest(change: &ManifestChange) -> Result<String, String> {
    let mut document = editable(&change.manifest)?;
    let needed = &change.min_api_version;

    if let Some(name) = &change.name {
        put(document.as_table_mut(), "name", value(name));
    }

    let listed = document.get("min_api_version").and_then(Item::as_str);

    if listed.is_none_or(|listed| version(listed) < version(needed)) {
        put(document.as_table_mut(), "min_api_version", value(needed));
    }

    add_permissions(&mut document, &change.permissions);
    Ok(document.to_string())
}
