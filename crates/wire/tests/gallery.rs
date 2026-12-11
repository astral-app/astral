use astral_wire::gallery::{component_name, components};
use serde_json::json;

#[test]
fn component_names_drop_trailing_ids() {
    assert_eq!(component_name("dm.row:1100000000000000223"), "dm.row");
    assert_eq!(
        component_name("navigation.channel:19"),
        "navigation.channel"
    );
    assert_eq!(component_name("message-row"), "message-row");
    assert_eq!(component_name("tab2"), "tab2");
    assert_eq!(component_name("odd:"), "odd:");
}

#[test]
fn components_keep_the_first_example_and_count_uses() {
    let tree = json!({
        "kind": "view",
        "props": {},
        "children": [
            { "kind": "view", "props": { "accessibilityId": "dm.row:1", "height": 56 }, "children": [
                { "kind": "text", "props": { "text": "first" }, "children": [] }
            ] },
            { "kind": "view", "props": { "accessibilityId": "dm.row:2", "height": 60 }, "children": [] },
            { "kind": "image", "props": { "accessibilityId": "you-bar-card" }, "children": [] }
        ]
    });

    let list = components(&tree, "tour");
    let list = list.as_array().unwrap();

    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["name"], "dm.row");
    assert_eq!(list[0]["uses"], 2);
    assert_eq!(list[0]["nodes"], 2);
    assert_eq!(list[0]["props"]["height"], 56);
    assert_eq!(list[0]["screen"], "tour");
    assert_eq!(list[0]["node"]["children"][0]["props"]["text"], "first");
    assert_eq!(list[1]["name"], "you-bar-card");
    assert_eq!(list[1]["kind"], "image");
}
