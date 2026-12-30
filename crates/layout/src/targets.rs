use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::{Frame, Tree, child_path, edges, is_hidden, text, visible_children};

const LABEL_LENGTH: usize = 40;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct SmallTarget {
    pub path: String,
    pub label: String,
    pub width: f32,
    pub height: f32,
}

fn spoken_text(tree: &Tree, into: &mut String) {
    if let Some(label) = text(&tree.props, "accessibilityLabel") {
        into.push_str(label);
        return;
    }

    if let Some(text) = text(&tree.props, "text") {
        into.push_str(text);
    }

    for span in tree
        .props
        .get("spans")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(text) = span.get("text").and_then(Value::as_str) {
            into.push_str(text);
        }
    }

    for child in &tree.children {
        if into.len() >= LABEL_LENGTH {
            break;
        }

        spoken_text(child, into);
    }
}

fn label_of(tree: &Tree) -> String {
    let mut spoken = String::new();
    spoken_text(tree, &mut spoken);
    let trimmed = spoken.trim();

    match trimmed.char_indices().nth(LABEL_LENGTH) {
        Some((end, _)) => format!("{}…", &trimmed[..end]),
        None if trimmed.is_empty() => text(&tree.props, "accessibilityId")
            .unwrap_or(tree.kind.as_str())
            .to_owned(),
        None => trimmed.to_owned(),
    }
}

pub(crate) fn touch_slop(props: &Map<String, Value>) -> [f32; 4] {
    let around = edges(props.get("hitSlop")).unwrap_or_default();

    edges(props.get("hitSlopEdges"))
        .unwrap_or(around)
        .map(|edge| edge.max(0.0))
}

fn tappable(tree: &Tree) -> bool {
    text(&tree.props, "role") == Some("button")
        || text(&tree.props, "accessibilityRole") == Some("button")
}

fn visit(
    tree: &Tree,
    path: &str,
    frames: &BTreeMap<String, Frame>,
    minimum: f32,
    found: &mut Vec<SmallTarget>,
) {
    if is_hidden(tree) {
        return;
    }

    if tappable(tree)
        && let Some([_, _, width, height]) = frames.get(path).copied()
        && width > 0.0
        && height > 0.0
        && let [left, top, right, bottom] = touch_slop(&tree.props)
        && (left + width + right < minimum || top + height + bottom < minimum)
    {
        found.push(SmallTarget {
            path: path.to_owned(),
            label: label_of(tree),
            width,
            height,
        });
    }

    for (index, child) in visible_children(tree).iter().enumerate() {
        visit(child, &child_path(path, index), frames, minimum, found);
    }
}

pub fn small_targets(
    tree: &Tree,
    frames: &BTreeMap<String, Frame>,
    minimum: f32,
) -> Vec<SmallTarget> {
    let mut found = Vec::new();
    visit(tree, "", frames, minimum, &mut found);
    found
}
