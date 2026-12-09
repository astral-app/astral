use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::properties;
use super::tag::{Op, Tag};

const TEXT_BLOCK: char = '\u{2592}';
const MAX_PLACEHOLDER: usize = 48;

#[derive(Default)]
struct View {
    kind: String,
    props: Map<String, Value>,
    children: Vec<i64>,
}

#[derive(Default)]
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
    let count = usize::try_from(length).unwrap_or(MAX_PLACEHOLDER).div_ceil(2).min(MAX_PLACEHOLDER);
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
    value.as_str().map_or_else(|| "view".to_owned(), str::to_owned)
}

impl Replay {
    pub fn with_names(names: Vec<Option<String>>) -> Replay {
        Replay {
            names,
            ..Replay::default()
        }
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
                Value::Object(hidden) => placeholder(hidden.get("n").and_then(Value::as_u64).unwrap_or_default()),
                other => other.clone(),
            },
            Some(Tag::Array) => Value::Array(value.as_array().into_iter().flatten().map(|item| self.tagged(name, item)).collect()),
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
        for entry in value.get("m").and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = entry.get(0).and_then(Value::as_u64).and_then(|id| self.property_name(id)) else {
                continue;
            };
            let readable = self.tagged(&name, entry.get(1).unwrap_or(&Value::Null));
            named.insert(name, readable);
        }
        named
    }

    fn apply_props(&self, view: &mut View, props: &Value) {
        for entry in props.as_array().into_iter().flatten() {
            let (Some(id), Some(tag)) = (entry.get(0).and_then(Value::as_u64), entry.get(1).and_then(Value::as_u64)) else {
                continue;
            };
            let Some(name) = self.property_name(id) else { continue };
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
        let Some(view) = self.views.get_mut(&parent) else { return };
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
        let Some(code) = op.get(0).and_then(Value::as_u64).and_then(|code| u8::try_from(code).ok()) else {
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
        for op in batch.get("ops").and_then(Value::as_array).into_iter().flatten() {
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
        Some(json!({ "id": id, "kind": view.kind, "props": view.props, "children": children }))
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
        let Ok(value) = serde_json::from_str::<Value>(line) else { continue };
        if let Some(table) = value.get("properties").and_then(Value::as_array) {
            names = table.iter().map(|name| name.as_str().map(str::to_owned)).collect();
        } else if value.get("ops").is_some() {
            batches.push(value);
        }
    }
    Dump { names, batches }
}

pub fn replay(text: &str, through: usize) -> Value {
    let dump = parse_dump(text);
    let mut replay = Replay::with_names(dump.names);
    for batch in dump.batches.iter().take(through) {
        replay.apply_batch(batch);
    }
    json!({ "batches": dump.batches.len(), "tree": replay.tree() })
}
