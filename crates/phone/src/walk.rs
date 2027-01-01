//! Shows the way something that happened took through a plugin's main.lua: the statements that ran, how each condition
//! went and what it compared, found by doing it again on a phone nobody looks at.

use std::collections::BTreeMap;

use astral_core::lua::branches::{self, BranchKind, Passed, Site};
use astral_core::lua::live_values;
use serde::{Deserialize, Serialize};

use crate::hunt::restart;
use crate::silence::{Compared, Replay, follow, what_it_did, why_not_running};
use crate::simulator::Simulator;

const MOST_COMPARED: usize = 4;

#[derive(Clone, Debug, Deserialize)]
pub struct Way {
    pub plugin: String,
    #[serde(flatten)]
    pub replay: Replay,
}

/// A statement that ran, by where it starts in main.lua.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ran {
    pub at: usize,
    pub runs: usize,
}

/// How often a condition went each way, with the values it had the last time.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Checked {
    pub at: usize,
    pub line: usize,
    pub yes: usize,
    pub no: usize,
    pub value: String,
    pub compared: Vec<Compared>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub value: String,
}

/// The locals a line names, with their last values.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Values {
    pub line: usize,
    pub values: Vec<Named>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Walk {
    pub ran: Vec<Ran>,
    pub checked: Vec<Checked>,
    pub values: Vec<Values>,
    pub error: Option<String>,
}

fn is_condition(kind: BranchKind) -> bool {
    matches!(
        kind,
        BranchKind::If | BranchKind::While | BranchKind::Repeat
    )
}

fn checks(plugin: &str, sites: &[Site], trail: &[Passed]) -> Vec<Checked> {
    let mut checked: BTreeMap<usize, Checked> = BTreeMap::new();
    let mut compared: Vec<(usize, Compared)> = Vec::new();

    for passed in trail {
        match passed {
            Passed::Compared(site, left, right) => compared.push((
                sites[*site].at,
                Compared {
                    text: sites[*site].text.clone(),
                    left: left.clone(),
                    right: right.clone(),
                },
            )),
            Passed::Went(site, side) if is_condition(sites[*site].kind) => {
                let condition = &sites[*site];
                let inside = condition.at..condition.end;
                let mine = core::mem::take(&mut compared);

                if condition.chunk != plugin {
                    continue;
                }

                let check = checked.entry(*site).or_default();
                check.at = condition.at;
                check.line = condition.line;
                check.yes += usize::from(*side);
                check.no += usize::from(!*side);
                check.compared = mine
                    .into_iter()
                    .filter(|(at, _)| inside.contains(at))
                    .map(|(_, compared)| compared)
                    .take(MOST_COMPARED)
                    .collect();
            }
            Passed::Was(site, value) => {
                if let Some(check) = checked.get_mut(site) {
                    check.value.clone_from(value);
                }
            }
            _ => {}
        }
    }

    checked.into_values().collect()
}

/// The values the lines of a file held since revision `seen`.
pub(crate) fn values_of(chunk: &str, seen: u64) -> Vec<Values> {
    live_values::changed(seen)["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|line| line["chunk"] == chunk)
        .filter_map(|line| {
            Some(Values {
                line: usize::try_from(line["line"].as_u64()?).ok()?,
                values: serde_json::from_value(line["values"].clone()).ok()?,
            })
        })
        .collect()
}

/// Does what led to a moment again and tells which way it took through the plugin at its end.
pub fn walk(simulator: &mut Simulator, way: &Way) -> Result<Walk, String> {
    let plugin = way.plugin.as_str();
    let mut seen = 0;
    live_values::start(plugin, &[]);
    let followed = follow(simulator, plugin, &way.replay, || {
        branches::trail();
        branches::stepped();
        seen = live_values::changed(u64::MAX)["revision"]
            .as_u64()
            .unwrap_or_default();
    });

    let walked = followed.map(|()| {
        let sites = branches::sites();
        let ran = branches::stepped()
            .into_iter()
            .filter(|(site, _)| sites[*site].chunk == plugin)
            .map(|(site, runs)| Ran {
                at: sites[site].at,
                runs,
            })
            .collect();

        Walk {
            ran,
            checked: checks(plugin, &sites, &branches::trail()),
            values: values_of(plugin, seen),
            error: why_not_running(plugin).or_else(|| what_it_did(plugin).1),
        }
    });

    live_values::stop();
    branches::set_following(false);
    restart(plugin);

    walked
}
