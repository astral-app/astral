use serde_json::{Map, Value, json};

use crate::{Tree, css, is_hidden, visible_range};

pub const SHOWN_SPANS: &str = "shownSpans";

pub fn shown(tree: &Tree, node: &Value) -> Value {
    let range = visible_range(tree);
    let children: Vec<Value> = node["children"]
        .as_array()
        .map(|nodes| {
            tree.children[range.clone()]
                .iter()
                .zip(&nodes[range])
                .map(|(tree, node)| shown(tree, node))
                .collect()
        })
        .unwrap_or_default();
    let mut shown = node.as_object().cloned().unwrap_or_default();
    let mut props = tree.props.clone();

    if is_hidden(tree) {
        props.insert("hidden".to_owned(), Value::Bool(true));
    }

    if tree.kind == "navigator" && !children.is_empty() {
        props.insert("index".to_owned(), Value::from(children.len() - 1));
    }

    if css::is_text(tree) {
        props.insert(SHOWN_SPANS.to_owned(), Value::Array(spans(tree)));
    }

    shown.insert("props".to_owned(), Value::Object(props));
    shown.insert("children".to_owned(), Value::Array(children));

    Value::Object(shown)
}

fn spans(tree: &Tree) -> Vec<Value> {
    if let Some(Value::Array(runs)) = tree.props.get("spans") {
        return runs.iter().map(span).collect();
    }

    let words = ["text", "value"]
        .iter()
        .find_map(|key| tree.props.get(*key).and_then(Value::as_str))
        .unwrap_or_default();
    let monospace = tree.props.get("fontFamily").and_then(Value::as_str) == Some("monospace");

    vec![json!({ "text": words, "bold": false, "monospace": monospace })]
}

fn span(run: &Value) -> Value {
    let Some(fields) = run.as_object() else {
        return json!({});
    };
    let mut kept = Map::new();

    for key in ["text", "color", "background"] {
        if let Some(value) = fields.get(key).and_then(Value::as_str) {
            kept.insert(key.to_owned(), Value::from(value));
        }
    }

    for key in ["bold", "monospace"] {
        kept.insert(
            key.to_owned(),
            Value::Bool(fields.get(key) == Some(&Value::Bool(true))),
        );
    }

    if let Some(image) = span_image(fields.get("image")) {
        kept.insert("image".to_owned(), Value::from(image));
    }

    Value::Object(kept)
}

fn span_image(image: Option<&Value>) -> Option<&str> {
    let uri = match image? {
        Value::String(uri) => uri.as_str(),
        Value::Object(fields) => fields.get("uri")?.as_str()?,
        _ => return None,
    };

    uri.starts_with("https://").then_some(uri)
}
