use astral_core::app::phoenix_nodes::{Node, Prop, decode};
use astral_core::wire::{preview, properties};
use serde_json::json;

fn text_of(node: &Node) -> Option<String> {
    let property = properties::current().text;
    node.props().iter().find_map(|(id, value)| match value {
        Prop::Text(text) if *id == property => Some(String::from_utf8_lossy(text).into_owned()),
        _ => None,
    })
}

fn texts(node: &Node, found: &mut Vec<String>) {
    found.extend(text_of(node));
    node.children().iter().for_each(|child| texts(child, found));
}

#[test]
fn insert_previews_decode_to_the_built_tree() {
    let spec = json!([{ "type": "view", "row": true, "children": [
        { "type": "text", "text": "Translated" },
        { "type": "text", "text": "Show original", "action": "original" }
    ] }]);
    let root = decode(&preview::insert(&spec)).expect("nodes");
    let row = &root.children()[0];
    assert_eq!(row.kind(), b"view");
    let mut found = Vec::new();
    texts(row, &mut found);
    assert_eq!(found, ["Translated", "Show original"]);
}

#[test]
fn decoration_previews_put_pills_after_the_author() {
    let spec = json!({ "author": "adrian", "tags": [
        { "text": "DEV" },
        { "text": "OP", "shape": "op", "colors": [0xFFFF_0000u32, 0xFF00_00FFu32] }
    ] });
    let root = decode(&preview::decoration(&spec)).expect("nodes");
    let mut found = Vec::new();
    texts(&root, &mut found);
    assert_eq!(found, ["adrian", "DEV", "OP"]);
    let gradient = properties::current().background_gradient;
    let op = &root.children()[2];
    assert!(
        op.props()
            .iter()
            .any(|(id, value)| *id == gradient && matches!(value, Prop::Gradient(_, colors) if colors.len() == 2))
    );
}

#[test]
fn decoding_rejects_empty_input() {
    assert!(decode(&[]).is_none());
}
