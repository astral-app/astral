use astral_layout::shown::shown;
use astral_layout::{Request, Tree, layout};
use serde_json::{Value, json};

fn show(node: &Value) -> Value {
    let tree: Tree = serde_json::from_value(node.clone()).expect("tree");

    shown(&tree, node)
}

fn screen(name: &str, props: Value) -> Value {
    json!({ "kind": "view", "props": props, "children": [{ "kind": "text", "props": { "text": name } }] })
}

fn navigator(index: usize, screens: Vec<Value>) -> Value {
    json!({ "kind": "navigator", "props": { "index": index }, "children": screens })
}

fn names(node: &Value) -> Vec<&str> {
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|screen| screen["children"][0]["props"]["text"].as_str())
        .collect()
}

#[test]
fn a_navigator_shows_its_current_screen_and_what_shows_through_it() {
    let opaque = show(
        &(navigator(
            2,
            vec![
                screen("home", json!({})),
                screen("chat", json!({})),
                screen("profile", json!({})),
            ],
        )),
    );
    assert_eq!(names(&opaque), ["profile"]);
    assert_eq!(opaque["props"]["index"], 0);

    let see_through = show(
        &(navigator(
            1,
            vec![
                screen("chat", json!({})),
                screen("menu", json!({ "presentation": "transparentModal" })),
            ],
        )),
    );
    assert_eq!(names(&see_through), ["chat", "menu"]);

    let sheets = show(
        &(navigator(
            2,
            vec![
                screen("home", json!({})),
                screen("settings", json!({ "presentation": "pageSheet" })),
                screen("account", json!({ "presentation": "pageSheet" })),
            ],
        )),
    );
    assert_eq!(names(&sheets), ["settings", "account"]);
}

#[test]
fn showing_a_shown_tree_again_changes_nothing() {
    let once = show(
        &(navigator(
            1,
            vec![
                screen("chat", json!({})),
                screen("menu", json!({ "presentation": "transparentModal" })),
            ],
        )),
    );

    assert_eq!(show(&once), once);
}

#[test]
fn hidden_nodes_and_text_runs_are_read_the_way_core_draws_them() {
    let shown_text = show(
        &(json!({ "kind": "view", "children": [
        { "kind": "view", "props": { "display": "none" } },
        { "kind": "text", "props": { "text": "plain", "fontFamily": "monospace" } },
        { "kind": "text", "props": { "spans": [
            { "text": "bold", "bold": true, "color": "#ff0000ff", "image": "http://insecure.png" },
            { "image": { "uri": "https://cdn.discordapp.com/emoji.png" } },
            "stray",
        ] } },
    ] })),
    );
    let children = &shown_text["children"];

    assert_eq!(children[0]["props"]["hidden"], true);
    assert_eq!(
        children[1]["props"]["shownSpans"],
        json!([{ "text": "plain", "bold": false, "monospace": true }])
    );
    assert_eq!(
        children[2]["props"]["shownSpans"],
        json!([
            { "text": "bold", "color": "#ff0000ff", "bold": true, "monospace": false },
            { "bold": false, "monospace": false, "image": "https://cdn.discordapp.com/emoji.png" },
            {},
        ])
    );
}

#[test]
fn a_shown_tree_lays_out_on_the_same_paths() {
    let full = navigator(
        1,
        vec![
            screen("chat", json!({ "width": 100, "height": 50 })),
            screen(
                "menu",
                json!({ "presentation": "transparentModal", "width": 80, "height": 40 }),
            ),
        ],
    );
    let frames = |value: Value| {
        layout(
            &serde_json::from_value::<Request>(
                json!({ "width": 390.0, "height": 800.0, "tree": value }),
            )
            .expect("request"),
        )
    };

    assert_eq!(frames(full.clone()), frames(show(&(full))));
}

#[test]
fn every_field_the_phone_reads_survives_and_drawn_runs_stay_as_sent() {
    let runs = json!([{ "text": "edited", "size": 11, "backgroundColor": "#5865f2" }]);
    let node = json!({ "kind": "view", "id": 7, "key": "row", "children": [
        { "kind": "text", "id": 8, "props": { "spans": runs.clone() } },
        { "kind": "input", "id": 9, "props": { "placeholder": "Message #chat" } },
    ] });
    let shown = show(&node);

    assert_eq!(
        (shown["id"].clone(), shown["key"].clone()),
        (json!(7), json!("row"))
    );
    assert_eq!(shown["children"][0]["id"], 8);
    assert_eq!(shown["children"][0]["props"]["spans"], runs);
    assert_eq!(shown["children"][1]["props"]["spans"], Value::Null);
    assert_eq!(
        shown["children"][1]["props"]["placeholder"],
        "Message #chat"
    );
}
