use std::collections::BTreeSet;

use astral_wire::kind_defaults::kind_defaults;
use serde_json::{Value, json};

fn screen(children: &Value) -> Value {
    json!({ "kind": "view", "props": {}, "children": children })
}

fn tracked() -> BTreeSet<String> {
    ["color", "radius"].into_iter().map(str::to_owned).collect()
}

#[test]
fn a_value_every_node_of_a_kind_shares_becomes_its_default() {
    let input =
        json!({ "kind": "input", "props": { "color": "#fff", "radius": 4 }, "children": [] });
    let other =
        json!({ "kind": "input", "props": { "color": "#fff", "radius": 8 }, "children": [] });
    let trees = [screen(&json!([input, other])), screen(&json!([input]))];

    let defaults = kind_defaults(&trees, &tracked());

    assert_eq!(
        defaults["input"],
        *json!({ "color": "#fff" }).as_object().unwrap()
    );
}

#[test]
fn kinds_seen_on_one_screen_or_untracked_props_give_no_defaults() {
    let fill =
        json!({ "kind": "swipeFill", "props": { "color": "#000", "width": 175 }, "children": [] });
    let trees = [screen(&json!([fill, fill, fill])), screen(&json!([]))];

    let defaults = kind_defaults(&trees, &tracked());

    assert!(!defaults.contains_key("swipeFill"));
}
