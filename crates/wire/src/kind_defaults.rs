use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::capture::CapturedScreen;

const MIN_NODES: usize = 3;
const MIN_SCREENS: usize = 2;

#[derive(Default)]
struct Seen {
    nodes: usize,
    screens: BTreeSet<usize>,
    values: BTreeMap<String, (usize, BTreeSet<String>, Value)>,
}

pub fn screen_tree(screen: &CapturedScreen) -> Value {
    let batches = screen
        .batches
        .iter()
        .filter_map(|bytes| crate::replay::prepare(bytes))
        .collect::<Vec<_>>();

    crate::replay::render_prepared(screen.properties.clone(), &batches)["tree"].take()
}

fn visit(
    node: &Value,
    screen: usize,
    tracked: &BTreeSet<String>,
    seen: &mut BTreeMap<String, Seen>,
) {
    let kind = node["kind"].as_str().unwrap_or("view");
    let entry = seen.entry(kind.to_owned()).or_default();
    entry.nodes += 1;
    entry.screens.insert(screen);

    for (name, value) in node["props"].as_object().into_iter().flatten() {
        if !tracked.contains(name) {
            continue;
        }

        let (count, distinct, example) = entry
            .values
            .entry(name.clone())
            .or_insert_with(|| (0, BTreeSet::new(), value.clone()));
        *count += 1;
        distinct.insert(value.to_string());
        *example = value.clone();
    }

    for child in node["children"].as_array().into_iter().flatten() {
        visit(child, screen, tracked, seen);
    }
}

pub fn kind_defaults(
    trees: &[Value],
    tracked: &BTreeSet<String>,
) -> BTreeMap<String, Map<String, Value>> {
    let mut seen = BTreeMap::new();

    for (screen, tree) in trees.iter().enumerate() {
        visit(tree, screen, tracked, &mut seen);
    }

    seen.into_iter()
        .filter(|(_, entry)| entry.nodes >= MIN_NODES && entry.screens.len() >= MIN_SCREENS)
        .map(|(kind, entry)| {
            let constant = entry
                .values
                .into_iter()
                .filter(|(_, (count, distinct, _))| *count == entry.nodes && distinct.len() == 1)
                .map(|(name, (_, _, value))| (name, value))
                .collect::<Map<_, _>>();

            (kind, constant)
        })
        .filter(|(_, constant)| !constant.is_empty())
        .collect()
}
