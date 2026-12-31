use serde_json::{Value, json};

use crate::choices::{CHOICE, SHORT_CHOICE};
use crate::dress::FIRST_ASTRAL_NODE;
use crate::pages::{CLEAR, MENU};
use crate::rest::visit;

const OVER: i32 = 100_000_000;

pub fn is_laid_over(route: &str) -> bool {
    matches!(route, CHOICE | SHORT_CHOICE | CLEAR | MENU)
}

pub fn lay_over(under: &Value, tree: &Value) -> Option<Value> {
    if let Some((button, popover)) = open_popover(tree) {
        return laid(under, popover, |page| labelled(page, button));
    }

    laid(under, last_sheet(tree)?, top_page)
}

fn laid(
    under: &Value,
    part: &Value,
    place: impl Fn(&mut Value) -> Option<&mut Value>,
) -> Option<Value> {
    let mut part = part.clone();
    visit(&mut part, &raise);
    let mut page = under.clone();
    place(&mut page)?["children"].as_array_mut()?.push(part);

    Some(page)
}

fn open_popover(node: &Value) -> Option<(&str, &Value)> {
    let children = node["children"].as_array()?;

    children
        .iter()
        .find(|child| child["kind"] == "popover")
        .and_then(|popover| Some((node["props"]["accessibilityLabel"].as_str()?, popover)))
        .or_else(|| children.iter().find_map(open_popover))
}

fn labelled<'a>(node: &'a mut Value, label: &str) -> Option<&'a mut Value> {
    if node["props"]["accessibilityLabel"] == label {
        return Some(node);
    }

    node["children"]
        .as_array_mut()?
        .iter_mut()
        .find_map(|child| labelled(child, label))
}

fn is_raised(id: i32) -> bool {
    (OVER..FIRST_ASTRAL_NODE).contains(&id) || id >= FIRST_ASTRAL_NODE + OVER
}

pub fn recorded_id(id: i32) -> i32 {
    if is_raised(id) { id - OVER } else { id }
}

/// The node on the screen of one in the page's own tree, the other way round from [`recorded_id`].
pub fn raised_id(id: i32) -> i32 {
    id + OVER
}

/// The sheet's own nodes among those under a finger, or all of them where the finger missed it.
pub fn on_sheet(nodes: &[i32]) -> Vec<i32> {
    let raised: Vec<i32> = nodes.iter().copied().filter(|id| is_raised(*id)).collect();

    if raised.is_empty() {
        nodes.to_vec()
    } else {
        raised
    }
}

fn raise(node: &mut Value) {
    if let Some(id) = node["id"].as_i64() {
        node["id"] = json!(id + i64::from(OVER));
    }
}

fn last_sheet(node: &Value) -> Option<&Value> {
    let inside = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .rev()
        .find_map(last_sheet);

    inside.or_else(|| (node["kind"] == "sheet").then_some(node))
}

fn top_page(node: &mut Value) -> Option<&mut Value> {
    let is_navigator = node["kind"] == "navigator";
    let is_sheet = node["kind"] == "sheet";
    let has_sheet = last_sheet(node).is_some();

    if is_sheet && !holds_sheet(node) {
        return Some(node);
    }

    let children = node["children"].as_array_mut()?;

    if has_sheet {
        return children
            .iter_mut()
            .rev()
            .find(|child| last_sheet(child).is_some())
            .and_then(top_page);
    }

    if is_navigator {
        return children.last_mut();
    }

    children.iter_mut().find_map(top_page)
}

fn holds_sheet(node: &Value) -> bool {
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|child| last_sheet(child).is_some())
}
