use serde_json::{Value, json};

use crate::rest::visit;

const OVER: i64 = 100_000_000;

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
    if node["kind"] == "sheet" {
        return Some(node);
    }

    node["children"]
        .as_array()?
        .iter()
        .rev()
        .find_map(last_sheet)
}

fn top_page(node: &mut Value) -> Option<&mut Value> {
    let is_navigator = node["kind"] == "navigator";
    let children = node["children"].as_array_mut()?;

    if is_navigator {
        return children.last_mut();
    }

    children.iter_mut().find_map(top_page)
}
