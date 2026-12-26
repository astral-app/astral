//! The studio's saved files: what they hold, and a write that keeps what other tabs saved meanwhile.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::adopt::{Open, followed};
use crate::merge::{Collection, State, lenient, merge, readable};
use crate::shelf::Project;

const MAX_VERSIONS: usize = 40;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct StoredOpen {
    collection: String,
    plugin: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default, deserialize_with = "readable")]
    collections: Vec<Collection>,
    #[serde(default, deserialize_with = "lenient")]
    open: Option<StoredOpen>,
    #[serde(default, deserialize_with = "lenient")]
    deleted: BTreeMap<String, f64>,
    #[serde(default, deserialize_with = "lenient")]
    worn: BTreeMap<String, String>,
    #[serde(flatten)]
    rest: Map<String, Value>,
}

/// The projects as the page holds them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Held {
    pub projects: Vec<Project>,
    #[serde(default)]
    pub open: Option<Open>,
    #[serde(default)]
    pub deleted: BTreeMap<String, f64>,
    #[serde(default)]
    pub worn: BTreeMap<String, String>,
}

/// The saved projects, or nothing when the file isn't one.
pub fn read(text: &str) -> Option<Held> {
    let stored: Stored = serde_json::from_str(text).ok()?;
    let projects: Vec<Project> = stored.collections.into_iter().map(Into::into).collect();
    let open = stored.open.map(|open| Open {
        project: open.collection,
        addon: open.plugin,
    });

    Some(Held {
        open: followed(open, &projects),
        projects,
        deleted: stored.deleted,
        worn: stored.worn,
    })
}

pub fn write(held: Held) -> Result<String, String> {
    let stored = Stored {
        collections: held.projects.into_iter().map(Into::into).collect(),
        open: held.open.map(|open| StoredOpen {
            collection: open.project,
            plugin: open.addon,
        }),
        deleted: held.deleted,
        worn: held.worn,
        rest: Map::new(),
    };

    serde_json::to_string(&stored).map_err(|error| error.to_string())
}

/// Every addon's saved versions, newest first.
pub type Versions = BTreeMap<String, Vec<Value>>;

/// One write to a studio file.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Whole { text: String },
    Erase,
    Projects { text: String },
    Version { addon: String, version: Value },
    Forget { addon: String },
}

fn saved_at(version: &Value) -> f64 {
    version.get("at").and_then(Value::as_f64).unwrap_or(0.0)
}

/// Adds a version to an addon's saved ones and drops the oldest when there are too many.
pub fn keep_version(mut versions: Versions, addon: String, version: Value) -> Versions {
    let kept = versions.entry(addon).or_default();
    kept.insert(0, version);
    kept.sort_by(|first, second| saved_at(second).total_cmp(&saved_at(first)));
    kept.truncate(MAX_VERSIONS);

    versions
}

fn merged_projects(saved: Option<&str>, text: String, now_ms: f64) -> Result<String, String> {
    let theirs = saved.and_then(|saved| serde_json::from_str::<Stored>(saved).ok());

    let (Some(theirs), Ok(mut ours)) = (theirs, serde_json::from_str::<Stored>(&text)) else {
        return Ok(text);
    };

    let merged = merge(
        &State {
            collections: std::mem::take(&mut ours.collections),
            deleted: std::mem::take(&mut ours.deleted),
        },
        &State {
            collections: theirs.collections,
            deleted: theirs.deleted,
        },
        now_ms,
    );
    ours.collections = merged.collections;
    ours.deleted = merged.deleted;

    serde_json::to_string(&ours).map_err(|error| error.to_string())
}

/// What a file holds after a change, or nothing when it goes.
pub fn changed(saved: Option<&str>, change: Change, now_ms: f64) -> Result<Option<String>, String> {
    let versions = || -> Versions {
        saved
            .and_then(|saved| serde_json::from_str(saved).ok())
            .unwrap_or_default()
    };
    let written = |versions: &Versions| {
        serde_json::to_string(versions)
            .map(Some)
            .map_err(|error| error.to_string())
    };

    match change {
        Change::Whole { text } => Ok(Some(text)),
        Change::Erase => Ok(None),
        Change::Projects { text } => merged_projects(saved, text, now_ms).map(Some),
        Change::Version { addon, version } => written(&keep_version(versions(), addon, version)),
        Change::Forget { addon } => {
            let mut versions = versions();
            versions.remove(&addon);
            written(&versions)
        }
    }
}
