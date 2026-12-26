//! Taking in the projects of the account or of another tab, without losing what only this studio has.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::merge::{Plugin, State, merge};
use crate::shelf::Project;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Open {
    pub project: String,
    pub addon: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Adopting {
    pub projects: Vec<Project>,
    #[serde(default)]
    pub deleted: BTreeMap<String, f64>,
    #[serde(default)]
    pub open: Option<Open>,
    pub theirs: State,
    /// Every version of each addon that this studio has had.
    #[serde(default)]
    pub seen: HashMap<String, Vec<f64>>,
    /// The version of each addon that the account has, unless another tab is heard.
    #[serde(default)]
    pub synced: Option<HashMap<String, f64>>,
    pub now_ms: f64,
}

/// An addon's version that a newer one replaced, and whether this studio is the only one that still has it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Replaced {
    pub addon: Plugin,
    pub unseen: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Adopted {
    pub projects: Vec<Project>,
    pub deleted: BTreeMap<String, f64>,
    pub open: Option<Open>,
    pub replaced: Vec<Replaced>,
}

fn by_id(state: &State) -> HashMap<&str, &Plugin> {
    state
        .plugins()
        .map(|plugin| (plugin.id.as_str(), plugin))
        .collect()
}

fn replaced(ours: &State, merged: &State, adopting: &Adopting) -> Vec<Replaced> {
    let mine = by_id(ours);
    let others = by_id(&adopting.theirs);

    merged
        .plugins()
        .filter_map(|winner| {
            let id = winner.id.as_str();

            if let Some(own) = mine.get(id).filter(|own| own.updated != winner.updated) {
                let unseen = adopting
                    .synced
                    .as_ref()
                    .is_some_and(|synced| synced.get(id) != Some(&own.updated));

                return Some(Replaced {
                    addon: (*own).clone(),
                    unseen,
                });
            }

            let other = others.get(id)?;
            let known = adopting
                .seen
                .get(id)
                .is_some_and(|versions| versions.contains(&other.updated));

            (!known && other.updated != winner.updated).then(|| Replaced {
                addon: (*other).clone(),
                unseen: true,
            })
        })
        .collect()
}

pub fn followed(open: Option<Open>, projects: &[Project]) -> Option<Open> {
    let Open { project, addon } = open?;
    let holds = |home: &&Project| home.addons.iter().any(|entry| entry.id == addon);
    let home = projects
        .iter()
        .filter(holds)
        .find(|home| home.id == project)
        .or_else(|| projects.iter().find(holds))?;

    Some(Open {
        project: home.id.clone(),
        addon,
    })
}

pub fn adopt(adopting: Adopting) -> Adopted {
    let ours = State {
        collections: adopting.projects.iter().cloned().map(Into::into).collect(),
        deleted: adopting.deleted.clone(),
    };
    let merged = merge(&ours, &adopting.theirs, adopting.now_ms);
    let replaced = replaced(&ours, &merged, &adopting);
    let projects: Vec<Project> = merged.collections.into_iter().map(Into::into).collect();

    Adopted {
        open: followed(adopting.open, &projects),
        projects,
        deleted: merged.deleted,
        replaced,
    }
}
