//! The studio's projects as the account and the browser store them, and how two copies become one.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

const TOMBSTONE_MS: f64 = 90.0 * 86_400_000.0;
const EXPANDED: &str = "expanded";

/// A field that is not what it should be counts as missing, so one odd value never costs a saved file.
pub(crate) fn lenient<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    deserializer: D,
) -> Result<T, D::Error> {
    Value::deserialize(deserializer).map(|value| serde_json::from_value(value).unwrap_or_default())
}

/// The entries that can be read, without the others.
pub(crate) fn readable<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let entries: Vec<Value> = lenient(deserializer)?;

    Ok(entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value(entry).ok())
        .collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Plugin {
    pub id: String,
    #[serde(default, deserialize_with = "lenient")]
    pub updated: f64,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    #[serde(default, deserialize_with = "lenient")]
    pub updated: f64,
    #[serde(default, deserialize_with = "readable")]
    pub plugins: Vec<Plugin>,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default, deserialize_with = "readable")]
    pub collections: Vec<Collection>,
    #[serde(default, deserialize_with = "lenient")]
    pub deleted: BTreeMap<String, f64>,
}

impl State {
    pub fn plugins(&self) -> impl Iterator<Item = &Plugin> {
        self.collections
            .iter()
            .flat_map(|collection| &collection.plugins)
    }
}

trait Stamped: Clone + Serialize {
    fn id(&self) -> &str;
    fn updated(&self) -> f64;
}

impl Stamped for Plugin {
    fn id(&self) -> &str {
        &self.id
    }

    fn updated(&self) -> f64 {
        self.updated
    }
}

impl Stamped for Collection {
    fn id(&self) -> &str {
        &self.id
    }

    fn updated(&self) -> f64 {
        self.updated
    }
}

fn merge_by_id<T: Stamped>(ours: &[T], theirs: &[T], pick: impl Fn(&T, &T) -> T) -> Vec<T> {
    let others: HashMap<&str, &T> = theirs.iter().map(|item| (item.id(), item)).collect();
    let mut seen = HashSet::new();
    let mut merged = Vec::with_capacity(ours.len().max(theirs.len()));

    for item in ours {
        if seen.insert(item.id()) {
            merged.push(
                others
                    .get(item.id())
                    .map_or_else(|| item.clone(), |other| pick(item, other)),
            );
        }
    }

    for item in theirs {
        if seen.insert(item.id()) {
            merged.push(item.clone());
        }
    }

    merged
}

/// Copies changed in the same millisecond are told apart by their text, so both sides pick the same one.
fn ours_wins<T: Stamped>(ours: &T, theirs: &T) -> bool {
    if ours.updated() == theirs.updated() {
        serde_json::to_string(ours).ok() >= serde_json::to_string(theirs).ok()
    } else {
        ours.updated() > theirs.updated()
    }
}

fn newer<T: Stamped>(ours: &T, theirs: &T) -> T {
    if ours_wins(ours, theirs) {
        ours.clone()
    } else {
        theirs.clone()
    }
}

fn merge_collection(ours: &Collection, theirs: &Collection) -> Collection {
    let (latest, other) = if ours_wins(ours, theirs) {
        (ours, theirs)
    } else {
        (theirs, ours)
    };
    let mut rest = latest.rest.clone();

    if let Some(expanded) = ours.rest.get(EXPANDED) {
        rest.insert(EXPANDED.into(), expanded.clone());
    }

    Collection {
        id: latest.id.clone(),
        updated: latest.updated,
        plugins: merge_by_id(&latest.plugins, &other.plugins, newer),
        rest,
    }
}

fn alive(deleted: &BTreeMap<String, f64>, id: &str, updated: f64) -> bool {
    deleted.get(id).is_none_or(|removed| *removed < updated)
}

fn newest_copies(collections: &[Collection]) -> BTreeMap<String, (usize, f64)> {
    let mut newest: BTreeMap<String, (usize, f64)> = BTreeMap::new();

    for (place, collection) in collections.iter().enumerate() {
        for plugin in &collection.plugins {
            let entry = newest
                .entry(plugin.id.clone())
                .or_insert((place, plugin.updated));

            if plugin.updated > entry.1 {
                *entry = (place, plugin.updated);
            }
        }
    }

    newest
}

/// Puts two copies together: the newest of each addon and project wins, what was deleted stays
/// deleted unless it was changed later, and our folded projects stay folded.
pub fn merge(ours: &State, theirs: &State, now_ms: f64) -> State {
    let mut deleted = theirs.deleted.clone();

    for (id, removed) in &ours.deleted {
        let entry = deleted.entry(id.clone()).or_insert(*removed);
        *entry = entry.max(*removed);
    }

    let mut collections: Vec<_> =
        merge_by_id(&ours.collections, &theirs.collections, merge_collection)
            .into_iter()
            .filter(|collection| alive(&deleted, &collection.id, collection.updated))
            .collect();
    let newest = newest_copies(&collections);

    for (place, collection) in collections.iter_mut().enumerate() {
        collection.plugins.retain(|plugin| {
            alive(&deleted, &plugin.id, plugin.updated)
                && newest
                    .get(&plugin.id)
                    .is_none_or(|(home, _)| *home == place)
        });
    }

    deleted.retain(|_, removed| *removed > now_ms - TOMBSTONE_MS);

    State {
        collections,
        deleted,
    }
}
