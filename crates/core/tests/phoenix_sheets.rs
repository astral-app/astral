use astral_core::app::phoenix_nodes::{Node, Prop};
use astral_core::app::phoenix_sheets::preview;
use astral_core::wire::properties;
use serde_json::{Value, json};

fn find<'a>(node: &'a Node, wanted: &dyn Fn(&Node) -> bool) -> Option<&'a Node> {
    if wanted(node) {
        return Some(node);
    }

    node.children().iter().find_map(|child| find(child, wanted))
}

fn number(node: &Node, property: u16) -> Option<f64> {
    node.props().iter().find_map(|(id, value)| match value {
        Prop::Number(number) if *id == property => Some(*number),
        _ => None,
    })
}

fn text(node: &Node, property: u16) -> Option<String> {
    node.props().iter().find_map(|(id, value)| match value {
        Prop::Text(bytes) if *id == property => Some(String::from_utf8_lossy(bytes).into_owned()),
        _ => None,
    })
}

fn sheet(items: &Value) -> Node {
    preview(&json!({ "items": items }))
}

fn image(node: &Node) -> &Node {
    find(node, &|node| node.kind() == b"image").expect("an image node")
}

#[test]
fn sizes_images_by_size_and_rounds_them_into_circles() {
    let keys = properties::current();
    let rendered =
        sheet(&json!([{ "type": "image", "url": "https://cdn/a.png", "size": 32, "round": true }]));
    let picture = image(&rendered);
    assert_eq!(number(picture, keys.width), Some(32.0));
    assert_eq!(number(picture, keys.height), Some(32.0));
    assert_eq!(number(picture, keys.radius), Some(16.0));
}

#[test]
fn gives_unsized_images_the_default_avatar_size() {
    let keys = properties::current();
    let rendered = sheet(&json!([{ "type": "image", "url": "https://cdn/a.png", "round": true }]));
    let picture = image(&rendered);
    assert_eq!(number(picture, keys.width), Some(40.0));
    assert_eq!(number(picture, keys.height), Some(40.0));
    assert_eq!(number(picture, keys.radius), Some(20.0));
}

#[test]
fn keeps_explicit_image_sizes() {
    let keys = properties::current();
    let rendered = sheet(
        &json!([{ "type": "image", "url": "https://cdn/a.png", "size": 40, "width": 240, "height": 160 }]),
    );
    let picture = image(&rendered);
    assert_eq!(number(picture, keys.width), Some(240.0));
    assert_eq!(number(picture, keys.height), Some(160.0));
    let square = sheet(&json!([{ "type": "image", "url": "https://cdn/a.png", "width": 96 }]));
    assert_eq!(number(image(&square), keys.height), Some(96.0));
}

#[test]
fn lets_a_column_take_the_room_left_in_a_row() {
    let keys = properties::current();
    let rendered = sheet(&json!([{
        "type": "row",
        "items": [
            { "type": "image", "url": "https://cdn/a.png", "size": 40 },
            { "type": "column", "items": [{ "type": "text", "text": "a review" }] },
        ],
    }]));
    let column = find(&rendered, &|node| {
        text(node, keys.direction).as_deref() == Some("column")
    })
    .expect("the column");
    assert_eq!(number(column, keys.flex), Some(1.0));
    assert_eq!(number(image(&rendered), keys.flex), None);
    let stacked =
        sheet(&json!([{ "type": "column", "items": [{ "type": "column", "items": [] }] }]));
    let inner = find(&stacked, &|node| {
        text(node, keys.direction).as_deref() == Some("column")
    })
    .expect("a column");
    assert_eq!(number(inner, keys.flex), None);
}

#[test]
fn draws_every_documented_icon_name_with_an_image_discord_has() {
    let keys = properties::current();
    let images = include_str!("../../../packages/sdk/res-images.txt");

    for name in [
        "thumbs_up",
        "thumbs_down",
        "star",
        "star_outline",
        "voice_normal",
        "chevron_right",
        "flag",
        "deny",
        "trash",
        "info",
        "link",
        "file",
        "warning",
    ] {
        let rendered = sheet(&json!([{ "type": "icon", "name": name }]));
        let uri = text(image(&rendered), keys.uri).expect("an icon uri");
        let resource = uri.strip_prefix("res://").expect("a res:// icon");
        assert!(
            images.lines().any(|line| line == resource),
            "{name} draws {uri}, which Discord does not have"
        );
    }

    let rendered = sheet(&json!([{ "type": "icon", "name": "circle_check" }]));
    assert_eq!(
        text(image(&rendered), keys.uri).as_deref(),
        Some("res://ic_mana_circle_check")
    );
}

#[test]
fn labels_tappable_items_for_screen_readers() {
    let keys = properties::current();
    let rendered = sheet(
        &json!([{ "type": "icon", "name": "copy", "action": "copy:R", "label": "Copy the Relative timestamp" }]),
    );
    let labelled = find(&rendered, &|node| {
        text(node, keys.accessibility_label).is_some()
    })
    .expect("a labelled node");
    assert_eq!(
        text(labelled, keys.accessibility_label).as_deref(),
        Some("Copy the Relative timestamp")
    );
    assert_eq!(text(labelled, keys.role).as_deref(), Some("button"));
}

#[test]
fn preview_json_lists_press_targets_and_inputs_in_order() {
    let json = astral_core::app::phoenix_preview::sheet_json(&json!({ "items": [
        { "type": "input", "key": "name", "action": "save", "change_action": "typed" },
        { "type": "buttons", "buttons": [
            { "label": "Cancel", "action": "cancel" },
            { "label": "Done", "action": "done" },
        ] },
    ] }));

    assert_eq!(
        json["actions"],
        json!([{ "send": 1 }, { "action": "cancel" }, { "action": "done" }])
    );
    assert_eq!(
        json["inputs"],
        json!([{ "action": "save", "change": "typed" }])
    );
    assert_eq!(json["node"]["kind"], "view");
}

#[test]
fn accepts_icon_names_written_as_full_resource_uris() {
    let keys = properties::current();

    for name in ["drag", "ic_mana_drag", "res://ic_mana_drag"] {
        let rendered = sheet(&json!([{ "type": "icon", "name": name }]));
        assert_eq!(
            text(image(&rendered), keys.uri).as_deref(),
            Some("res://ic_mana_drag"),
            "{name}"
        );
    }
}

#[test]
fn an_input_is_as_wide_as_its_sheet_or_shares_the_row_with_its_button() {
    let rendered = sheet(&json!([
        { "type": "input", "key": "name" },
        { "type": "input", "key": "sent", "action": "send" },
    ]));
    let alone = find(&rendered, &|node| node.kind() == b"input").expect("an input");
    assert_eq!(
        text(alone, properties::current().width).as_deref(),
        Some("fill")
    );

    let beside = find(&rendered, &|node| {
        node.kind() == b"input" && number(node, properties::current().flex).is_some()
    })
    .expect("the input beside its button");
    assert_eq!(number(beside, properties::current().flex), Some(1.0));
    assert_eq!(text(beside, properties::current().width), None);
}

#[test]
fn an_input_starts_with_the_value_it_is_given() {
    let rendered = sheet(&json!([{ "type": "input", "key": "name", "value": "Friends" }]));
    let field = find(&rendered, &|node| node.kind() == b"input").expect("an input");
    assert_eq!(
        text(field, properties::current().value).as_deref(),
        Some("Friends")
    );
}
