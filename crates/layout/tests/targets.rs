use astral_layout::targets::small_targets;
use astral_layout::{Request, Tree, layout};
use serde_json::json;

fn laid(tree: serde_json::Value) -> (Tree, std::collections::BTreeMap<String, [f32; 4]>) {
    let request = json!({ "width": 390.0, "height": 200.0, "tree": tree.clone() });
    let frames = layout(&serde_json::from_value::<Request>(request).expect("request"));
    (serde_json::from_value(tree).expect("tree"), frames)
}

fn request_tree() -> serde_json::Value {
    json!({ "kind": "view", "props": { "direction": "row", "gap": 8 }, "children": [
        { "kind": "view", "props": { "role": "button", "width": 24, "height": 24, "accessibilityLabel": "Close" } },
        { "kind": "view", "props": { "role": "button", "width": 120, "height": 48 }, "children": [
            { "kind": "text", "props": { "text": "Save changes" } },
        ] },
        { "kind": "view", "props": { "role": "button", "width": 30, "height": 30, "hidden": true } },
        { "kind": "view", "props": { "width": 10, "height": 10 } },
    ] })
}

#[test]
fn small_buttons_are_reported_with_their_label() {
    let (tree, frames) = laid(request_tree());
    let found = small_targets(&tree, &frames, 44.0);

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, "0");
    assert_eq!(found[0].label, "Close");
    assert_eq!((found[0].width, found[0].height), (24.0, 24.0));
}

#[test]
fn android_needs_bigger_targets_than_ios() {
    let (tree, frames) = laid(request_tree());

    assert_eq!(small_targets(&tree, &frames, 48.0).len(), 1);
    assert_eq!(small_targets(&tree, &frames, 50.0).len(), 2);
    assert_eq!(small_targets(&tree, &frames, 50.0)[1].label, "Save changes");
}

#[test]
fn the_touch_border_around_a_button_counts_as_part_of_it() {
    let button = |slop: serde_json::Value| {
        let mut props = json!({ "role": "button", "width": 32, "height": 32 });
        props
            .as_object_mut()
            .expect("props")
            .extend(slop.as_object().expect("slop").clone());
        let (tree, frames) = laid(json!({ "kind": "view", "props": props }));
        small_targets(&tree, &frames, 44.0).len()
    };

    assert_eq!(button(json!({})), 1);
    assert_eq!(button(json!({ "hitSlop": 16 })), 0);
    assert_eq!(button(json!({ "hitSlopEdges": [12, 12, 0, 0] })), 0);
    assert_eq!(button(json!({ "hitSlopEdges": [12, 0, 0, 0] })), 1);
}
