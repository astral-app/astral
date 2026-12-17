use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::properties;
use super::tag::{Op, Tag};

const TEXT_BLOCK: char = '\u{2592}';
const MAX_PLACEHOLDER: usize = 48;

#[derive(Clone, Default)]
struct View {
    kind: String,
    props: Map<String, Value>,
    children: Vec<i64>,
}

#[derive(Clone, Default)]
pub struct Replay {
    names: Vec<Option<String>>,
    views: HashMap<i64, View>,
    root: Option<i64>,
}

fn css_color(argb: i64) -> Value {
    let argb = argb as u32;
    Value::String(format!("#{:06x}{:02x}", argb & 0x00FF_FFFF, argb >> 24))
}

fn placeholder(length: u64) -> Value {
    let count = usize::try_from(length)
        .unwrap_or(MAX_PLACEHOLDER)
        .div_ceil(2)
        .min(MAX_PLACEHOLDER);
    Value::String(TEXT_BLOCK.to_string().repeat(count))
}

fn colour_named(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with("color") || lower == "background" || lower == "bg" || lower == "tint"
}

fn ids(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|list| list.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

fn kind_text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| "view".to_owned(), str::to_owned)
}

impl Replay {
    pub fn with_names(names: Vec<Option<String>>) -> Replay {
        Replay {
            names,
            ..Replay::default()
        }
    }

    pub fn learn_names(&mut self, names: Vec<Option<String>>) {
        self.names = names;
    }

    fn property_name(&self, id: u64) -> Option<String> {
        let id = u16::try_from(id).ok()?;

        if self.names.is_empty() {
            return properties::name_of(id).map(str::to_owned);
        }

        self.names.get(usize::from(id)).cloned().flatten()
    }

    fn readable(&self, name: &str, tag: u64, value: &Value) -> Value {
        match Tag::parse(u8::try_from(tag).unwrap_or(u8::MAX)) {
            Some(Tag::Long) => value.as_i64().map_or(Value::Null, css_color),
            Some(Tag::Int) if colour_named(name) => value.as_i64().map_or(Value::Null, css_color),
            Some(Tag::String) => match value {
                Value::Object(hidden) => {
                    placeholder(hidden.get("n").and_then(Value::as_u64).unwrap_or_default())
                }
                other => other.clone(),
            },
            Some(Tag::Array) => Value::Array(
                value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|item| self.tagged(name, item))
                    .collect(),
            ),
            Some(Tag::Map) => Value::Object(self.named_map(value)),
            _ => value.clone(),
        }
    }

    fn tagged(&self, name: &str, item: &Value) -> Value {
        let tag = item.get(0).and_then(Value::as_u64).unwrap_or_default();
        self.readable(name, tag, item.get(1).unwrap_or(&Value::Null))
    }

    fn named_map(&self, value: &Value) -> Map<String, Value> {
        let mut named = Map::new();

        for entry in value
            .get("m")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(name) = entry
                .get(0)
                .and_then(Value::as_u64)
                .and_then(|id| self.property_name(id))
            else {
                continue;
            };

            let readable = self.tagged(&name, entry.get(1).unwrap_or(&Value::Null));
            named.insert(name, readable);
        }

        named
    }

    fn apply_props(&self, view: &mut View, props: &Value) {
        for entry in props.as_array().into_iter().flatten() {
            let (Some(id), Some(tag)) = (
                entry.get(0).and_then(Value::as_u64),
                entry.get(1).and_then(Value::as_u64),
            ) else {
                continue;
            };

            let Some(name) = self.property_name(id) else {
                continue;
            };

            let value = entry.get(2).unwrap_or(&Value::Null);

            if tag == u64::from(Tag::Null as u8) {
                view.props.remove(&name);
            } else {
                let readable = self.readable(&name, tag, value);
                view.props.insert(name, readable);
            }
        }
    }

    fn edit_children(&mut self, parent: i64, edits: &Value) {
        let Some(view) = self.views.get_mut(&parent) else {
            return;
        };

        let mut children = Vec::with_capacity(view.children.len());
        let mut cursor = 0;

        for edit in edits.as_array().into_iter().flatten() {
            let keep = edit.get(0).and_then(Value::as_u64).unwrap_or_default() as usize;
            let drop = edit.get(1).and_then(Value::as_u64).unwrap_or_default() as usize;
            let end = (cursor + keep).min(view.children.len());
            children.extend_from_slice(&view.children[cursor..end]);
            cursor = (end + drop).min(view.children.len());
            children.extend(ids(edit.get(2).unwrap_or(&Value::Null)));
        }

        children.extend_from_slice(&view.children[cursor..]);
        view.children = children;
    }

    pub fn apply(&mut self, op: &Value) {
        let Some(code) = op
            .get(0)
            .and_then(Value::as_u64)
            .and_then(|code| u8::try_from(code).ok())
        else {
            return;
        };

        let argument = |index: usize| op.get(index).unwrap_or(&Value::Null);
        let view_id = argument(1).as_i64().unwrap_or_default();

        match Op::parse(code) {
            Some(Op::Create) => {
                let mut view = View {
                    kind: kind_text(argument(2)),
                    ..View::default()
                };

                self.apply_props(&mut view, argument(3));
                self.views.insert(view_id, view);
            }
            Some(Op::Update) => {
                if let Some(mut view) = self.views.remove(&view_id) {
                    self.apply_props(&mut view, argument(2));
                    self.views.insert(view_id, view);
                }
            }
            Some(Op::SetChildren) => {
                if let Some(view) = self.views.get_mut(&view_id) {
                    view.children = ids(argument(2));
                }
            }
            Some(Op::Remove) => {
                for id in ids(argument(1)) {
                    self.views.remove(&id);
                }
            }
            Some(Op::SetRoot) => self.root = Some(view_id),
            Some(Op::EditChildren) => self.edit_children(view_id, argument(2)),
            _ => {}
        }
    }

    pub fn apply_batch(&mut self, batch: &Value) {
        for op in batch
            .get("ops")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            self.apply(op);
        }
    }

    fn tree_of(&self, id: i64, depth: usize, budget: &mut usize) -> Option<Value> {
        let view = self.views.get(&id)?;

        if *budget == 0 || depth > super::view_tree::MAX_DUMP_DEPTH {
            return None;
        }

        *budget -= 1;
        let children: Vec<Value> = view
            .children
            .iter()
            .filter_map(|child| self.tree_of(*child, depth + 1, budget))
            .collect();
        let mut node = Map::with_capacity(4);
        node.insert("id".into(), Value::from(id));
        node.insert("kind".into(), Value::String(view.kind.clone()));
        node.insert("props".into(), Value::Object(view.props.clone()));
        node.insert("children".into(), Value::Array(children));

        Some(Value::Object(node))
    }

    pub fn tree(&self) -> Option<Value> {
        let mut budget = super::view_tree::MAX_DUMP_NODES;
        self.tree_of(self.root?, 0, &mut budget)
    }
}

pub struct Dump {
    pub names: Vec<Option<String>>,
    pub batches: Vec<Value>,
}

pub fn parse_dump(text: &str) -> Dump {
    let mut names = Vec::new();
    let mut batches = Vec::new();

    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };

        if let Some(table) = value.get("properties").and_then(Value::as_array) {
            names = table
                .iter()
                .map(|name| name.as_str().map(str::to_owned))
                .collect();
        } else if value.get("ops").is_some() {
            batches.push(value);
        }
    }

    Dump { names, batches }
}

pub fn render_batches(names: Vec<Option<String>>, batches: &[Vec<u8>]) -> Value {
    let tree = visit_states(names, batches, |_| {});
    json!({ "batches": batches.len(), "tree": tree })
}

pub fn read(bytes: &[u8]) -> Option<Value> {
    let (_, line) = super::summary::summarise_with_text(bytes);
    serde_json::from_str::<Value>(&line).ok()
}

pub fn prepare(original: &[u8]) -> Option<Value> {
    match super::rewrite::rewritten(original) {
        Some(bytes) => read(&bytes),
        None => read(original),
    }
}

pub fn visit_states(
    names: Vec<Option<String>>,
    batches: &[Vec<u8>],
    mut each: impl FnMut(&Value),
) -> Option<Value> {
    super::properties::resolve_names(&names);
    let mut replay = Replay::with_names(names);

    for original in batches {
        if let Some(batch) = prepare(original) {
            replay.apply_batch(&batch);

            if let Some(tree) = replay.tree() {
                each(&tree);
            }
        }
    }

    replay.tree()
}

pub fn render_prepared(names: Vec<Option<String>>, batches: &[Value]) -> Value {
    super::properties::resolve_names(&names);
    let mut replay = Replay::with_names(names);

    for batch in batches {
        replay.apply_batch(batch);
    }

    json!({ "batches": batches.len(), "tree": replay.tree() })
}

pub fn replay(text: &str, through: usize) -> Value {
    let dump = parse_dump(text);
    let mut replay = Replay::with_names(dump.names);

    for batch in dump.batches.iter().take(through) {
        replay.apply_batch(batch);
    }

    json!({ "batches": dump.batches.len(), "tree": replay.tree() })
}

const MAX_DIFFERENCES: usize = 500;

fn base_key(node: &Value) -> String {
    let kind = node["kind"].as_str().unwrap_or("view");

    match node["props"]["accessibilityId"].as_str() {
        Some(identifier) => format!("{kind}[{identifier}]"),
        None => kind.to_owned(),
    }
}

fn node_key(node: &Value, ordinal: usize) -> String {
    let base = base_key(node);

    if ordinal == 0 && base.ends_with(']') {
        base
    } else {
        format!("{base}#{ordinal}")
    }
}

fn keyed_children(node: &Value) -> Vec<(String, &Value)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|child| {
            let ordinal = seen.entry(base_key(child)).or_default();
            let key = node_key(child, *ordinal);
            *ordinal += 1;
            (key, child)
        })
        .collect()
}

const NAMED_ANCESTORS: usize = 3;

fn compact(path: &[String]) -> String {
    let named: Vec<usize> = path
        .iter()
        .enumerate()
        .filter(|(_, segment)| segment.contains('['))
        .map(|(index, _)| index)
        .collect();

    let Some(last_named) = named.last().copied() else {
        return path.join(" > ");
    };

    let kept: Vec<usize> = named
        .iter()
        .rev()
        .take(NAMED_ANCESTORS)
        .rev()
        .copied()
        .chain(last_named + 1..path.len())
        .collect();
    let shown: Vec<&str> = kept.iter().map(|index| path[*index].as_str()).collect();
    let skipped = kept.first().is_some_and(|first| *first > 0);
    format!("{}{}", if skipped { "… " } else { "" }, shown.join(" > "))
}

fn subtree_size(node: &Value) -> usize {
    1 + node["children"]
        .as_array()
        .map_or(0, |children| children.iter().map(subtree_size).sum())
}

fn push(differences: &mut Vec<Value>, difference: Value) {
    if differences.len() < MAX_DIFFERENCES {
        differences.push(difference);
    }
}

fn diff_props(path: &[String], left: &Value, right: &Value, differences: &mut Vec<Value>) {
    let empty = Map::new();
    let left = left["props"].as_object().unwrap_or(&empty);
    let right = right["props"].as_object().unwrap_or(&empty);
    let mut names: Vec<&String> = left.keys().chain(right.keys()).collect();
    names.sort();
    names.dedup();

    for name in names {
        let (before, after) = (left.get(name), right.get(name));

        if before != after {
            push(
                differences,
                json!({ "change": "prop", "path": compact(path), "name": name, "before": before, "after": after }),
            );
        }
    }
}

fn diff_nodes(path: &mut Vec<String>, left: &Value, right: &Value, differences: &mut Vec<Value>) {
    diff_props(path, left, right, differences);
    let right_children = keyed_children(right);
    let left_children = keyed_children(left);

    for (key, child) in &left_children {
        path.push(key.clone());

        match right_children.iter().find(|(other, _)| other == key) {
            Some((_, other)) => diff_nodes(path, child, other, differences),
            None => push(
                differences,
                json!({ "change": "removed", "path": compact(path), "nodes": subtree_size(child) }),
            ),
        }

        path.pop();
    }

    for (key, child) in &right_children {
        if !left_children.iter().any(|(other, _)| other == key) {
            path.push(key.clone());
            push(
                differences,
                json!({ "change": "added", "path": compact(path), "nodes": subtree_size(child) }),
            );
            path.pop();
        }
    }
}

pub fn diff_trees(left: &Value, right: &Value) -> Vec<Value> {
    let mut differences = Vec::new();

    match (left.is_null(), right.is_null()) {
        (true, true) => {}
        (false, true) => push(
            &mut differences,
            json!({ "change": "removed", "path": node_key(left, 0), "nodes": subtree_size(left) }),
        ),
        (true, false) => push(
            &mut differences,
            json!({ "change": "added", "path": node_key(right, 0), "nodes": subtree_size(right) }),
        ),
        (false, false) => diff_nodes(&mut vec![node_key(left, 0)], left, right, &mut differences),
    }

    differences
}

pub fn diff(left: &str, left_through: usize, right: &str, right_through: usize) -> Value {
    let before = replay(left, left_through);
    let after = replay(right, right_through);
    let differences = diff_trees(&before["tree"], &after["tree"]);
    json!({ "differences": differences, "truncated": differences.len() >= MAX_DIFFERENCES })
}
