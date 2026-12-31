use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::merge::{Action, Bucket};

pub use astral_sync_format::Stores;

use astral_sync_format::{MAX_STORAGE_BYTES, MAX_STORAGE_STORE_BYTES};

const IDENTITY_KEYS: [&str; 2] = ["id", "name"];

/// What this device saved: every synced key, with `null` for one that holds nothing.
#[derive(Clone, Debug, Default)]
pub struct LocalStores {
    pub stores: Stores,
    pub removed: BTreeSet<(String, String)>,
}

impl LocalStores {
    pub fn without_removals(&self) -> LocalStores {
        LocalStores {
            stores: self.stores.clone(),
            removed: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct MergedStores {
    pub stores: Stores,
    pub actions: Vec<Action>,
    pub skipped: Vec<String>,
}

fn entries(value: &Value) -> Option<Bucket> {
    match value {
        Value::Object(entries) => Some(entries.clone()),
        Value::Array(items) if items.is_empty() => Some(Map::new()),
        _ => None,
    }
}

fn merge_entry(
    base: Option<&Value>,
    local: Option<&Value>,
    remote: Option<&Value>,
) -> Option<Value> {
    if local == remote || remote == base {
        return local.cloned();
    }

    if local == base {
        return remote.cloned();
    }

    match (local, remote) {
        (Some(local), Some(remote)) => Some(merge_changed(base, local, remote)),
        (kept, None) | (None, kept) => kept.cloned(),
    }
}

fn merge_changed(base: Option<&Value>, local: &Value, remote: &Value) -> Value {
    if let (Value::Array(mine), Value::Array(theirs)) = (local, remote) {
        let previous = base
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();

        return merge_list(previous, mine, theirs).map_or_else(|| remote.clone(), Value::Array);
    }

    let (Some(mine), Some(theirs)) = (entries(local), entries(remote)) else {
        return remote.clone();
    };

    let previous = base.and_then(entries).unwrap_or_default();
    let keys: BTreeSet<&String> = mine.keys().chain(theirs.keys()).collect();

    Value::Object(
        keys.into_iter()
            .filter_map(|key| {
                let merged = merge_entry(previous.get(key), mine.get(key), theirs.get(key))?;
                Some((key.clone(), merged))
            })
            .collect(),
    )
}

fn identity(item: &Value, named: bool) -> String {
    IDENTITY_KEYS
        .iter()
        .filter(|_| named)
        .find_map(|key| {
            let value = item
                .get(key)
                .filter(|value| value.is_string() || value.is_number())?;
            Some(format!("{key}:{value}"))
        })
        .unwrap_or_else(|| item.to_string())
}

fn by_identity(items: &[Value], named: bool) -> Option<BTreeMap<String, &Value>> {
    let found: BTreeMap<String, &Value> = items
        .iter()
        .map(|item| (identity(item, named), item))
        .collect();

    (found.len() == items.len()).then_some(found)
}

fn merge_list(base: &[Value], local: &[Value], remote: &[Value]) -> Option<Vec<Value>> {
    merge_list_by(base, local, remote, true).or_else(|| merge_list_by(base, local, remote, false))
}

fn merge_list_by(
    base: &[Value],
    local: &[Value],
    remote: &[Value],
    named: bool,
) -> Option<Vec<Value>> {
    let previous = by_identity(base, named)?;
    let mine = by_identity(local, named)?;
    by_identity(remote, named)?;
    let mut merged: Vec<(String, Value)> = remote
        .iter()
        .filter_map(|theirs| {
            let id = identity(theirs, named);
            let value = merge_entry(
                previous.get(&id).copied(),
                mine.get(&id).copied(),
                Some(theirs),
            )?;
            Some((id, value))
        })
        .collect();
    let mut next = 0;

    for item in local {
        let id = identity(item, named);

        if let Some(position) = merged.iter().position(|(existing, _)| *existing == id) {
            next = position + 1;
            continue;
        }

        if let Some(value) = merge_entry(previous.get(&id).copied(), Some(item), None) {
            merged.insert(next, (id, value));
            next += 1;
        }
    }

    Some(merged.into_iter().map(|(_, value)| value).collect())
}

fn bytes(store: &Bucket) -> usize {
    serde_json::to_string(store).map_or(usize::MAX, |text| text.len())
}

fn merge_key(
    base: Option<&Value>,
    mine: &Value,
    theirs: Option<&Value>,
    removed: bool,
) -> Option<Value> {
    if !mine.is_null() {
        return merge_entry(base, Some(mine), theirs);
    }

    theirs.filter(|_| !(removed && base == theirs)).cloned()
}

fn merge_store(
    plugin: &str,
    base: &Bucket,
    local: &LocalStores,
    remote: &Bucket,
) -> (Bucket, Vec<Action>) {
    let mut store = remote.clone();
    let mut actions = Vec::new();

    for (key, mine) in local.stores.get(plugin).into_iter().flatten() {
        let removed = local.removed.contains(&(plugin.to_owned(), key.clone()));
        let value = merge_key(base.get(key), mine, remote.get(key), removed);

        if value.as_ref().unwrap_or(&Value::Null) != mine {
            actions.push(Action::SetStorage {
                plugin: plugin.to_owned(),
                key: key.clone(),
                value: value.clone(),
            });
        }

        match value {
            Some(value) => store.insert(key.clone(), value),
            None => store.remove(key),
        };
    }

    (store, actions)
}

/// Merges what plugins saved, item by item. A plugin whose data would not fit keeps the cloud's copy.
pub fn merge_stores(base: &Stores, local: &LocalStores, remote: &Stores) -> MergedStores {
    let empty = Bucket::new();
    let mut merged = MergedStores::default();
    let mut total: usize = remote.values().map(bytes).sum();
    let plugins: BTreeSet<&String> = local.stores.keys().chain(remote.keys()).collect();

    for plugin in plugins {
        let theirs = remote.get(plugin).unwrap_or(&empty);
        let previous = base.get(plugin).unwrap_or(&empty);
        let (mut store, actions) = merge_store(plugin, previous, local, theirs);
        let size = bytes(&store);
        let others = total.saturating_sub(bytes(theirs));

        let fits = size <= MAX_STORAGE_STORE_BYTES && others + size <= MAX_STORAGE_BYTES;

        if !fits && store != *theirs {
            merged.skipped.push(plugin.clone());
            store = theirs.clone();
        } else {
            total = others + size;
            merged.actions.extend(actions);
        }

        if !store.is_empty() {
            merged.stores.insert(plugin.clone(), store);
        }
    }

    merged
}

/// The base that makes a download replace this device's data, without dropping what the cloud never had.
pub fn pull_base(base: &Stores, local: &Stores, remote: &Stores) -> Stores {
    let known = |plugin: &String, key: &String| {
        [base, remote].iter().any(|stores| {
            stores
                .get(plugin)
                .is_some_and(|store| store.contains_key(key))
        })
    };

    local
        .iter()
        .map(|(plugin, store)| {
            let kept = store
                .iter()
                .filter(|(key, _)| known(plugin, key))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();

            (plugin.clone(), kept)
        })
        .collect()
}

/// Leaves what was agreed on for the plugins that run on older data after a rollback as it was.
pub fn hold_stores(agreed: &mut Stores, previous: &Stores, held: &[String]) {
    for plugin in held {
        if let Some(store) = previous.get(plugin) {
            agreed.insert(plugin.clone(), store.clone());
        }
    }
}

/// What both sides agree on after a sync, so a key this device never had is not read as deleted.
pub fn agreed_stores(
    saved: &Stores,
    previous: &Stores,
    local: &LocalStores,
    skipped: &[String],
    failed: &[Action],
) -> Stores {
    let kept = |plugin: &String, key: &String| {
        skipped.contains(plugin)
            || failed.iter().any(|action| {
                matches!(action, Action::SetStorage { plugin: failed_plugin, key: failed_key, .. }
                    if failed_plugin == plugin && failed_key == key)
            })
    };

    local
        .stores
        .iter()
        .filter_map(|(plugin, keys)| {
            let store: Bucket = keys
                .keys()
                .filter_map(|key| {
                    let source = if kept(plugin, key) { previous } else { saved };
                    let value = source.get(plugin)?.get(key)?;
                    Some((key.clone(), value.clone()))
                })
                .collect();

            (!store.is_empty()).then(|| (plugin.clone(), store))
        })
        .collect()
}
