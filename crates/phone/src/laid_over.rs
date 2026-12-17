use serde_json::{Value, json};

use crate::choices::{CHOICE, SHORT_CHOICE};
use crate::pages::CLEAR;
use crate::rest::visit;

const OVER: i64 = 100_000_000;

pub fn is_laid_over(route: &str) -> bool {
    matches!(route, CHOICE | SHORT_CHOICE | CLEAR)
}

pub fn lay_sheet_over(under: &Value, tree: &Value) -> Option<Value> {
    let mut sheet = last_sheet(tree)?.clone();
    visit(&mut sheet, &raise);
    let mut page = under.clone();
    top_page(&mut page)?["children"].as_array_mut()?.push(sheet);

    Some(page)
}

pub fn recorded_id(id: i32) -> i32 {
    i32::try_from(i64::from(id) % OVER).unwrap_or(id)
}

fn raise(node: &mut Value) {
    if let Some(id) = node["id"].as_i64() {
        node["id"] = json!(id + OVER);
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
