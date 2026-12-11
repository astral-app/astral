use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const ID_KEY: &str = "accessibilityId";
const MAX_EXAMPLE_NODES: usize = 400;

pub fn component_name(id: &str) -> &str {
    let trimmed = id.trim_end_matches(|character: char| character.is_ascii_digit());

    match trimmed.strip_suffix(':') {
        Some(name) if trimmed.len() < id.len() => name,
        _ => id,
    }
}

fn node_count(node: &Value) -> usize {
    1 + children(node).iter().map(node_count).sum::<usize>()
}

fn children(node: &Value) -> &[Value] {
    node["children"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn node_props(node: &Value) -> Map<String, Value> {
    node["props"].as_object().cloned().unwrap_or_default()
}

struct Found {
    example: Value,
    uses: usize,
}

fn collect(node: &Value, found: &mut BTreeMap<String, Found>) {
    if let Some(id) = node["props"][ID_KEY].as_str() {
        let name = component_name(id).to_owned();

        found
            .entry(name)
            .and_modify(|entry| entry.uses += 1)
            .or_insert_with(|| Found {
                example: node.clone(),
                uses: 1,
            });
    }

    for child in children(node) {
        collect(child, found);
    }
}

pub fn components(tree: &Value, screen: &str) -> Value {
    let mut found = BTreeMap::new();
    collect(tree, &mut found);

    let list: Vec<Value> = found
        .into_iter()
        .map(|(name, entry)| {
            let nodes = node_count(&entry.example);
            let drawable = nodes <= MAX_EXAMPLE_NODES;

            json!({
                "name": name,
                "screen": screen,
                "uses": entry.uses,
                "nodes": nodes,
                "kind": entry.example["kind"],
                "props": node_props(&entry.example),
                "node": if drawable { entry.example } else { Value::Null },
            })
        })
        .collect();

    Value::Array(list)
}
