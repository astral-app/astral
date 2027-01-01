//! Checks that judge an addon the way a person would: by what the phone does, not by what the code says.

pub mod catch_up;
pub mod day;
pub mod dead_taps;
pub mod drafts;
pub mod guard;
mod heights;
pub mod look_alike;
pub mod modes;
pub mod movement;
pub mod old_information;
pub(crate) mod reach;
pub mod stage;
pub mod trial;

use astral_core::wire::provenance;
use serde::Serialize;
use serde_json::Value;

fn collect_made(node: &Value, addon: &str, offset: usize, found: &mut Vec<i64>) {
    let is_made_there = node["id"]
        .as_i64()
        .and_then(|id| i32::try_from(id).ok())
        .is_some_and(|id| {
            provenance::claims_on(id)
                .iter()
                .any(|claim| claim.owner == addon && claim.place == Some(offset))
        });

    if is_made_there {
        found.extend(node["id"].as_i64());
        return;
    }

    for child in node["children"].as_array().into_iter().flatten() {
        collect_made(child, addon, offset, found);
    }
}

/// Which addon made a node, and where in its code.
#[derive(Serialize)]
pub struct Maker {
    pub node: i32,
    pub addon: String,
    pub offset: Option<usize>,
    pub call: String,
}

/// The addons behind some nodes, in the order of the nodes.
pub fn makers(nodes: &[i32]) -> Vec<Maker> {
    nodes
        .iter()
        .flat_map(|&node| {
            provenance::claims_on(node)
                .into_iter()
                .map(move |claim| Maker {
                    node,
                    addon: claim.owner,
                    offset: claim.place,
                    call: claim.way,
                })
        })
        .collect()
}

/// The outermost nodes on `screen` that an addon's main file makes at `offset`.
pub fn made_at(screen: &Value, addon: &str, offset: usize) -> Vec<i64> {
    let mut found = Vec::new();
    collect_made(screen, addon, offset, &mut found);

    found
}
