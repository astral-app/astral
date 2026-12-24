use std::collections::BTreeSet;

use crate::complete::{Kind, Suggestion};

const PERMISSIONS: &str = include_str!("../../../packages/sdk/permissions.toml");
const LIST: &str = "permissions";

fn known() -> BTreeSet<&'static str> {
    PERMISSIONS
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .flat_map(|(_, value)| value.split('"').skip(1).step_by(2))
        .filter(|name| !name.is_empty())
        .collect()
}

/// The permissions a manifest can still ask for, when `offset` is in a string of its list.
pub fn manifest_permissions(manifest: &str, offset: usize) -> Vec<Suggestion> {
    let before = &manifest[..offset];

    let Some(list) = before.rfind(LIST).map(|at| &before[at + LIST.len()..]) else {
        return Vec::new();
    };

    let is_open = list.trim_start().starts_with('=') && !list.contains(']');

    if !is_open || list.matches('"').count() % 2 == 0 {
        return Vec::new();
    }

    known()
        .into_iter()
        .filter(|name| !manifest.contains(&format!("\"{name}\"")))
        .map(|name| Suggestion {
            label: name.to_owned(),
            kind: Kind::Value,
            detail: "permission".to_owned(),
            doc: String::new(),
        })
        .collect()
}
