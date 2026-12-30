use astral_layout::draw::{Drawing, draw, draw_inspected, labels, parse_color};
use astral_layout::{Request, Tree, layout};
use serde_json::json;

#[test]
fn colors_parse_from_rgba_hex() {
    assert_eq!(parse_color("#ff000080").map(|c| c[3]), Some(128.0 / 255.0));
    assert_eq!(parse_color("#00ff00"), Some([0.0, 1.0, 0.0, 1.0]));
    assert_eq!(parse_color("blurple"), None);
}

#[test]
fn shapes_sit_at_absolute_frames_and_skip_bare_views() {
    let request: Request = serde_json::from_value(json!({
        "width": 300.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": { "direction": "row", "padding": 10, "gap": 10 }, "children": [
            { "kind": "view", "props": { "width": 50, "height": 20, "background": "#5865f2ff", "radius": 8, "opacity": 0.5 } },
            { "kind": "view", "props": { "flex": 1, "height": "fill" }, "children": [
                { "kind": "text", "props": { "text": "hi", "color": "#ffffffff", "fontSize": 14 } },
            ] },
            { "kind": "view", "props": { "hidden": true, "background": "#ff0000ff" } },
        ] },
        "texts": { "1.0": { "pieces": [["word", 12.0, 0.0]], "line": 18.0 } },
    }))
    .expect("request");
    let shapes = draw(&request.tree, &layout(&request)).shapes;

    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].frame, [10.0, 10.0, 50.0, 20.0]);
    assert_eq!(shapes[0].radii, [8.0; 4]);
    assert!((shapes[0].fill[3] - 0.5).abs() < 1e-6);
    assert_eq!(shapes[1].frame[..2], [70.0, 10.0]);
    assert_eq!(
        shapes[1].label.as_ref().map(|label| label.text.as_str()),
        Some("hi")
    );
    assert_eq!(shapes[1].label.as_ref().map(|label| label.size), Some(14.0));
}

#[test]
fn pictures_and_gradients_reach_the_draw_list() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": { "backgroundGradient": { "angle": 90, "colors": ["#ff0000ff", "#00ff00ff", "#0000ffff"] } }, "children": [
            { "kind": "image", "props": { "width": 20, "height": 20, "uri": "res://icon", "tint": "#ffffffff" } },
        ] },
    }))
    .expect("request");
    let shapes = draw(&request.tree, &layout(&request)).shapes;
    let gradient = shapes[0].gradient.as_ref().expect("gradient");

    let stops: Vec<f32> = gradient.stops.iter().map(|stop| stop.at).collect();

    assert_eq!((gradient.angle, stops), (90.0, vec![0.0, 0.5, 1.0]));
    assert_eq!(gradient.stops[0].color, [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(gradient.stops[2].color, [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(shapes[1].image.as_deref(), Some("res://icon"));
    assert_eq!(shapes[1].tint, Some([1.0; 4]));
}

#[test]
fn scrolled_content_keeps_its_own_space_and_sticks_to_its_end() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "list", "props": { "stickToEnd": true, "height": "fill" }, "children": [
            { "kind": "view", "props": { "height": 80, "background": "#ff0000ff" } },
            { "kind": "view", "props": { "height": 80, "background": "#00ff00ff" } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    assert_eq!(drawing.scrollers[0].viewport, [0.0, 0.0, 100.0, 100.0]);
    assert_eq!(drawing.scrollers[0].max, [0.0, 60.0]);
    assert_eq!(drawing.scrollers[0].offset, [0.0, 60.0]);
    assert_eq!(drawing.shapes[1].frame[1], 80.0);
    assert_eq!(drawing.shapes[1].scroller, Some(0));
}

#[test]
fn styled_spans_become_runs() {
    let request: Request = serde_json::from_value(json!({
        "width": 200.0,
        "height": 100.0,
        "tree": { "kind": "text", "props": { "textAlign": "center", "lineHeight": 20, "spans": [
            { "text": "plain " },
            { "text": "bold", "bold": true, "color": "#ff0000ff" },
            { "text": " code", "monospace": true, "background": "#00000080" },
        ] } },
    }))
    .expect("request");
    let shapes = draw(&request.tree, &layout(&request)).shapes;
    let label = shapes[0].label.as_ref().expect("label");

    assert_eq!(label.text, "plain bold code");
    assert_eq!(
        (label.align.as_str(), label.line_height),
        ("center", Some(20.0))
    );
    assert_eq!(label.runs.len(), 3);
    assert_eq!(label.runs[1].weight, Some(700.0));
    assert_eq!(label.runs[1].color, Some([1.0, 0.0, 0.0, 1.0]));
    assert!(label.runs[2].monospace);
    assert!(label.runs[2].background.is_some());
}

#[test]
fn nested_scrollers_point_at_the_one_holding_them() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "view", "props": { "height": 20, "accessibilityId": "header" } },
            { "kind": "list", "props": { "height": 80 }, "children": [
                { "kind": "view", "props": { "height": 30, "accessibilityId": "row" } },
                { "kind": "hscroll", "props": { "height": 40 }, "children": [
                    { "kind": "view", "props": { "width": 300, "height": 40, "background": "#ff0000ff" } },
                ] },
            ] },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    let [list, strip] = &drawing.scrollers[..] else {
        panic!("two scrollers");
    };

    assert_eq!((list.parent, strip.parent), (None, Some(0)));
    assert_eq!(list.viewport[1], 20.0);
    assert_eq!(strip.viewport[1], 30.0);
    assert_eq!(drawing.shapes[0].scroller, Some(1));
    assert_eq!(drawing.shapes[0].frame[..2], [0.0, 0.0]);
    assert_eq!(drawing.targets[0].scroller, None);
    assert_eq!(drawing.targets[1].scroller, Some(0));
    assert_eq!(drawing.targets[1].frame[1], 0.0);
    assert!(drawing.targets[0].order < list.order && list.order < drawing.targets[1].order);
}

#[test]
fn a_button_without_a_name_becomes_a_target() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "view", "props": { "height": 30, "role": "button" } },
            { "kind": "view", "props": { "height": 30, "role": "header" } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    assert_eq!(drawing.targets.len(), 1);
    assert_eq!(drawing.targets[0].path, "0");
}

#[test]
fn pressables_and_inputs_become_targets() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "view", "props": { "height": 30, "accessibilityId": "astral.sheet.1", "background": "#ff0000ff" } },
            { "kind": "input", "props": { "height": 30, "value": "typed" } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    assert_eq!(drawing.targets.len(), 2);
    assert_eq!(drawing.targets[0].id.as_deref(), Some("astral.sheet.1"));
    assert_eq!(drawing.targets[0].frame, [0.0, 0.0, 100.0, 30.0]);
    assert!(drawing.targets[1].input);
    assert_eq!(drawing.targets[1].path, "1");
    assert_eq!(drawing.shapes[1].field.as_deref(), Some("1"));
}

#[test]
fn words_outside_a_control_can_be_read_but_not_touched() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "view", "props": { "height": 30, "role": "header", "accessibilityLabel": "Channels" } },
            { "kind": "view", "props": { "height": 30, "role": "button" }, "children": [
                { "kind": "view", "props": { "height": 10, "accessibilityLabel": "general" } },
            ] },
            { "kind": "view", "props": { "height": 30 } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));
    let found: Vec<(&str, bool)> = drawing
        .targets
        .iter()
        .map(|target| (target.path.as_str(), target.reading))
        .collect();

    assert_eq!(found, [("0", true), ("1", false)]);
}

#[test]
fn animated_nodes_become_media_targets() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "lottie", "props": { "width": 20, "height": 20, "uri": "res://wave" } },
            { "kind": "player", "props": { "width": 40, "height": 30, "uri": "https://example.com/clip.mp4" } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    assert_eq!(
        drawing.targets.iter().filter(|target| target.media).count(),
        2
    );
    assert!(drawing.shapes.iter().all(|shape| shape.image.is_none()));
}

#[test]
fn pictures_fade_with_everything_holding_them() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "view", "props": { "opacity": 0, "accessibilityId": "avatar-preload" }, "children": [
                { "kind": "image", "props": { "width": 40, "height": 40, "uri": "res://preloaded" } },
            ] },
            { "kind": "view", "props": { "opacity": 0.5 }, "children": [
                { "kind": "image", "props": { "width": 40, "height": 40, "uri": "res://faded", "opacity": 0.5 } },
            ] },
        ] },
    }))
    .expect("request");
    let shapes = draw(&request.tree, &layout(&request)).shapes;

    assert_eq!(shapes.len(), 1);
    assert_eq!(shapes[0].image.as_deref(), Some("res://faded"));
    assert!((shapes[0].opacity - 0.25).abs() < 1e-6);
}

#[test]
fn end_padding_lets_the_last_row_scroll_clear() {
    let request: Request = serde_json::from_value(json!({
        "width": 100.0,
        "height": 100.0,
        "tree": { "kind": "list", "props": { "stickToEnd": true, "height": "fill", "padding": [0, 0, 0, 25] }, "children": [
            { "kind": "view", "props": { "height": 80 } },
            { "kind": "view", "props": { "height": 80 } },
        ] },
    }))
    .expect("request");

    assert_eq!(
        draw(&request.tree, &layout(&request)).scrollers[0].max,
        [0.0, 85.0]
    );
}

fn drawn(tree: serde_json::Value) -> astral_layout::draw::Drawing {
    let request: Request =
        serde_json::from_value(json!({ "width": 100.0, "height": 200.0, "tree": tree }))
            .expect("request");

    draw(&request.tree, &layout(&request))
}

#[test]
fn transforms_move_scale_and_turn_what_a_node_holds() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "view", "props": { "absolute": true, "width": 40, "height": 40, "translateY": 50, "scaleFactor": 0.5 }, "children": [
            { "kind": "view", "props": { "width": 20, "height": 20, "radius": 4, "rotation": -90, "background": "#ff0000ff" } },
        ] },
    ] }));
    let shape = &drawing.shapes[0];

    assert_eq!(shape.frame, [10.0, 60.0, 10.0, 10.0]);
    assert_eq!((shape.rotation, shape.radii[0]), (-90.0, 2.0));
}

#[test]
fn clips_reach_what_they_hold_and_keep_the_corners_they_share() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "stack", "props": { "absolute": true, "width": 50, "height": 50, "clip": true, "radiusTopLeft": 12 }, "children": [
            { "kind": "view", "props": { "absolute": true, "width": 90, "height": 90, "background": "#ff0000ff", "accessibilityId": "wide" } },
        ] },
    ] }));
    let clip = drawing.shapes[0].clip.expect("clip");

    assert_eq!(clip.frame, [0.0, 0.0, 50.0, 50.0]);
    assert_eq!(clip.radii, [12.0, 0.0, 0.0, 0.0]);
    assert_eq!(drawing.targets[0].frame, [0.0, 0.0, 50.0, 50.0]);
}

#[test]
fn packed_gradient_colors_are_read_as_argb() {
    let drawing = drawn(
        json!({ "kind": "view", "props": { "backgroundGradient": [1_308_622_847, "#00000000"] } }),
    );
    let gradient = drawing.shapes[0].gradient.as_ref().expect("gradient");

    assert_eq!(gradient.angle, 180.0);
    assert_eq!(gradient.stops[0].color, [1.0, 1.0, 1.0, 77.0 / 255.0]);
}

#[test]
fn a_higher_z_index_is_drawn_later() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "view", "props": { "zIndex": 1, "height": 10, "background": "#ff0000ff" } },
        { "kind": "view", "props": { "height": 10, "background": "#00ff00ff" } },
    ] }));

    assert_eq!(drawing.shapes[1].fill, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn untouchable_layers_offer_no_targets() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "view", "props": { "width": 10, "height": 10, "on": ["press"] } },
        { "kind": "stack", "props": { "pointerEvents": "none", "accessibilityId": "cover" }, "children": [
            { "kind": "view", "props": { "width": 10, "height": 10, "accessibilityId": "held" } },
        ] },
        { "kind": "stack", "props": { "pointerEvents": "box-none", "accessibilityId": "frame" }, "children": [
            { "kind": "view", "props": { "width": 10, "height": 10, "accessibilityId": "button" } },
        ] },
    ] }));
    let ids: Vec<Option<&str>> = drawing
        .targets
        .iter()
        .map(|target| target.id.as_deref())
        .collect();

    assert_eq!(ids, [None, Some("button")]);
}

#[test]
fn a_sheet_among_siblings_floats_over_them_behind_its_scrim() {
    let drawing = drawn(
        json!({ "kind": "view", "props": { "width": "fill", "height": "fill" }, "children": [
        { "kind": "sheet", "props": { "fit": true, "background": "#ff0000ff", "scrimColor": "#00000080", "handleColor": "#ffffffff" }, "children": [
            { "kind": "scroll", "props": {}, "children": [{ "kind": "view", "props": { "height": 500 } }] },
        ] },
        { "kind": "view", "props": { "flex": 1, "background": "#00ff00ff" } },
    ] }),
    );
    let frames: Vec<_> = drawing.shapes.iter().map(|shape| shape.frame).collect();

    assert_eq!(frames[0], [0.0, 0.0, 100.0, 200.0]);
    assert_eq!(frames[1], [0.0, 0.0, 100.0, 200.0]);
    assert_eq!(frames[2], [0.0, 80.0, 100.0, 120.0]);
    assert_eq!(frames[3], [32.0, 88.0, 36.0, 4.0]);
    assert_eq!(drawing.scrollers[0].max, [0.0, 380.0]);
    assert!(drawing.targets[0].scrim);
}

#[test]
fn a_dimmer_a_worklet_fades_in_stays_clear() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "view", "props": { "height": 10, "worklet": {}, "background": "#ff0000ff" } },
        { "kind": "stack", "props": { "absolute": true, "width": "fill", "height": "fill", "pointerEvents": "none", "worklet": {}, "background": "#000000ff" } },
    ] }));

    assert_eq!(drawing.shapes.len(), 1);
    assert_eq!(drawing.shapes[0].fill, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_field_draws_its_placeholder_or_value_inside_its_padding() {
    let field = |value: &str| {
        let drawing = drawn(
            json!({ "kind": "input", "props": { "padding": [36, 8, 12, 8], "placeholder": "Search", "placeholderColor": "#00ff00ff", "color": "#ff0000ff", "value": value } }),
        );
        let shape = drawing.shapes.into_iter().next().expect("shape");
        let label = shape.label.expect("label");

        (shape.field, shape.frame[0], label.text, label.color)
    };

    assert_eq!(
        field(""),
        (
            Some(String::new()),
            36.0,
            "Search".to_owned(),
            [0.0, 1.0, 0.0, 1.0]
        )
    );
    assert_eq!(field("hi").2, "hi");
    assert_eq!(field("hi").3, [1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_tall_field_starts_its_placeholder_at_the_top() {
    let drawing = drawn(json!({ "kind": "input", "props": {
        "padding": [16, 14, 16, 14], "height": 128, "width": 300, "multiline": true, "placeholder": "Tell the world",
    } }));

    assert_eq!(drawing.shapes[0].frame[1], 14.0);
}

#[test]
fn a_label_keeps_its_padding_from_its_box() {
    let drawing = drawn(json!({ "kind": "text", "props": {
        "text": "Search", "padding": [4, 2, 4, 2], "background": "#ff0000ff", "width": 60, "height": 22,
    } }));

    let [behind, words] = &drawing.shapes[..] else {
        panic!("a box and its words");
    };

    assert!(behind.label.is_none() && behind.frame[0] == 0.0);
    assert!(words.label.is_some());
    assert_eq!(words.frame, [4.0, 2.0, 52.0, 18.0]);
}

#[test]
fn a_field_centres_its_line() {
    let drawing = drawn(
        json!({ "kind": "input", "props": { "height": 32, "padding": [0, 1, 0, 1], "placeholder": "Search", "fontSize": 16 } }),
    );
    let frame = drawing.shapes[0].frame;

    assert_eq!((frame[1], frame[3]), (6.0, 25.0));
}

#[test]
fn a_field_that_wraps_starts_at_its_top() {
    let drawing = drawn(
        json!({ "kind": "input", "props": { "height": 62, "padding": [0, 1, 0, 1], "value": "Search far and wide", "fontSize": 16 } }),
    );

    assert_eq!(drawing.shapes[0].frame[1], 1.0);
}

#[test]
fn the_fade_over_a_strips_start_shows_only_once_it_scrolls() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "stack", "props": { "absolute": true, "gravity": "start", "width": 50, "height": 30, "worklet": {}, "backgroundGradient": ["#202024ff", 2_105_380] } },
    ] }));

    assert!(drawing.shapes.is_empty());
}

#[test]
fn a_player_cuts_a_rounded_window_at_its_depth() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "player", "props": { "width": 80, "height": 40, "radius": 8, "uri": "a.mp4" } },
        { "kind": "view", "props": { "absolute": true, "width": 20, "height": 20, "background": "#ff0000ff" } },
    ] }));

    assert!(drawing.shapes[0].hole && drawing.shapes[0].radii == [8.0; 4]);
    assert!(!drawing.shapes[1].hole);
}

#[test]
fn a_shader_is_seen_through_a_window_too() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "shader", "props": { "width": 80, "height": 40, "shaderSource": "fn paint" } },
    ] }));

    assert!(drawing.shapes[0].hole && drawing.targets[0].media);
}

#[test]
fn a_tag_chip_keeps_its_shape_picture_and_gaps() {
    let tree: Tree = serde_json::from_value(json!({ "kind": "view", "children": [
        { "kind": "text", "props": { "fontSize": 14, "firstLineIndent": 22, "spans": [
            { "text": "", "bg": "#ffffff1a", "bgHeight": 14, "bgRadius": 3, "advance": 3.5 },
            { "text": "", "bg": "#ffffff1a", "image": { "uri": "https://a/b.png", "size": 9.5 } },
            { "text": "Tag", "scale": 0.75, "weight": 600, "italic": true },
        ] } },
    ] }))
    .expect("tree");
    let found = labels(&tree);
    let label = &found["0"];

    assert_eq!(label.indent, 22.0);
    assert_eq!(label.runs[0].advance, Some(3.5));
    assert_eq!(
        label.runs[0].chip.as_ref().map(|chip| chip.radius),
        Some(3.0)
    );
    assert!(label.runs[0].background.is_some());
    assert_eq!(
        label.runs[1].image.as_ref().and_then(|image| image.size),
        Some(9.5)
    );
    assert!(label.runs[2].italic && label.runs[2].scale == 0.75);
}

#[test]
fn border_sides_read_top_right_bottom_left() {
    let drawing = drawn(json!({ "kind": "view", "props": {
        "width": 80, "height": 40, "borderWidth": 1, "borderColor": "#ffffffff", "borderSides": [1, 0, 0, 1],
    } }));

    assert_eq!(drawing.shapes[0].border_sides, [true, true, false, false]);
}

#[test]
fn a_page_sheet_has_round_shoulders_over_a_dimmed_screen() {
    let drawing = drawn(json!({ "kind": "stack", "props": {}, "children": [
        { "kind": "view", "props": { "presentation": "pageSheet", "background": "#242429ff" } },
    ] }));

    assert_eq!(drawing.shapes[0].fill, [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(
        drawing.shapes[1].clip.as_ref().map(|clip| clip.radii),
        Some([38.0, 38.0, 0.0, 0.0])
    );
}

#[test]
fn an_emoji_run_keeps_its_size_and_slot() {
    let tree: Tree = serde_json::from_value(json!({ "kind": "view", "children": [
        { "kind": "text", "props": { "fontSize": 16, "spans": [
            { "text": "🔥", "image": { "uri": "emoji://1f525", "size": 48, "emoji": true, "width": 52 } },
            { "text": "wave", "image": { "uri": "https://a/b.webp", "size": 20, "emoji": true } },
        ] } },
    ] }))
    .expect("tree");
    let found = labels(&tree);
    let boxes: Vec<(f32, f32, bool)> = found["0"]
        .runs
        .iter()
        .filter_map(|run| {
            let emoji = run.emoji.as_ref()?;
            Some((emoji.size, emoji.width, run.image.is_some()))
        })
        .collect();

    assert_eq!(boxes, [(48.0, 52.0, false), (20.0, 20.0, true)]);
}

#[test]
fn a_sheet_over_a_sheet_leaves_the_one_behind_smaller_and_peeking_out() {
    let sheet = |color: &str| json!({ "kind": "view", "props": { "presentation": "pageSheet", "width": "fill", "height": "fill", "background": color } });
    let drawing = drawn(
        json!({ "kind": "navigator", "props": { "width": "fill", "height": "fill", "index": 2 }, "children": [
            { "kind": "view", "props": { "background": "#ffffffff" } },
            sheet("#ff0000ff"),
            sheet("#242429ff"),
        ] }),
    );
    let sheets: Vec<[f32; 2]> = drawing
        .shapes
        .iter()
        .filter(|shape| shape.clip.is_some())
        .map(|shape| [shape.frame[0].round(), shape.frame[1].round()])
        .collect();

    assert_eq!(sheets, [[16.0, 62.0], [0.0, 72.0]]);
}

#[test]
fn a_pager_rests_on_the_page_it_shows() {
    let page = json!({ "kind": "view", "props": { "width": 200, "height": 50 } });
    let request: Request = serde_json::from_value(json!({
        "width": 200, "height": 100,
        "tree": { "kind": "hscroll", "props": { "width": "fill", "height": 50, "page": { "index": 1 } }, "children": [
            { "kind": "view", "props": { "direction": "row" }, "children": [page, page] },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));

    assert_eq!(drawing.scrollers[0].offset, [200.0, 0.0]);
}

#[test]
fn inspecting_points_at_what_is_seen() {
    let request: Request = serde_json::from_value(json!({
        "width": 100,
        "height": 100,
        "texts": {},
        "tree": { "id": 1, "kind": "stack", "props": { "width": "fill", "height": "fill" }, "children": [
            { "id": 2, "kind": "view", "props": { "width": 10, "height": 10, "pointerEvents": "none", "background": "#ff0000ff" }, "children": [] },
            { "id": 3, "kind": "view", "props": { "width": 10, "height": 10, "opacity": 0, "background": "#ff0000ff" }, "children": [] },
        ] },
    }))
    .expect("a request");
    let frames = layout(&request);

    let paths = |drawing: Drawing| -> Vec<String> {
        drawing
            .targets
            .into_iter()
            .map(|target| target.path)
            .collect()
    };

    assert!(paths(draw(&request.tree, &frames)).is_empty());
    assert_eq!(paths(draw_inspected(&request.tree, &frames)), ["0"]);
}

#[test]
fn inspecting_keeps_buttons_that_draw_nothing_themselves() {
    let request: Request = serde_json::from_value(json!({
        "width": 100,
        "height": 100,
        "texts": {},
        "tree": { "id": 1, "kind": "stack", "props": { "width": "fill", "height": "fill" }, "children": [
            { "id": 2, "kind": "view", "props": { "width": 44, "height": 44, "on": ["press"] }, "children": [
                { "id": 3, "kind": "view", "props": { "width": 10, "height": 10, "background": "#ff0000ff" }, "children": [] },
            ] },
        ] },
    }))
    .expect("a request");
    let targets = draw_inspected(&request.tree, &layout(&request)).targets;
    let found: Vec<_> = targets
        .iter()
        .map(|target| (target.path.as_str(), target.unseen))
        .collect();

    assert_eq!(found, [("0", true), ("0.0", false)]);
}

#[test]
fn a_popover_opens_beside_its_button_over_everything() {
    let request: Request = serde_json::from_value(json!({
        "width": 400.0,
        "height": 800.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "view", "props": { "width": 400, "height": 40, "align": "end" }, "children": [
                { "kind": "view", "props": { "width": 40, "height": 40, "role": "button" }, "children": [
                    { "kind": "popover", "props": {
                        "minWidth": 220, "background": "#2c2d32ff", "opacity": 0, "offset": 10,
                        "edgeInset": 12, "placement": "bottom", "align": "auto", "scrim": "#000000cc",
                    }, "children": [
                        { "kind": "view", "props": { "height": 300, "accessibilityId": "row" } },
                    ] },
                ] },
            ] },
            { "kind": "view", "props": { "height": 40, "accessibilityId": "under" } },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));
    let ids: Vec<Option<&str>> = drawing
        .targets
        .iter()
        .map(|target| target.id.as_deref())
        .collect();
    let row = drawing.targets.last().expect("the popover's row");

    assert_eq!(ids, [None, Some("under"), None, Some("row")]);
    assert!(drawing.targets[2].scrim);
    assert_eq!(row.frame, [168.0, 50.0, 220.0, 300.0]);
    assert!(drawing.shapes.iter().any(|shape| shape.frame == row.frame));
}

#[test]
fn a_popover_in_a_scrolling_area_opens_beside_its_button() {
    let request: Request = serde_json::from_value(json!({
        "width": 400.0,
        "height": 800.0,
        "tree": { "kind": "view", "props": { "height": "fill" }, "children": [
            { "kind": "view", "props": { "height": 100 } },
            { "kind": "scroll", "props": { "height": 600, "width": "fill" }, "children": [
                { "kind": "view", "props": { "width": 40, "height": 40, "role": "button" }, "children": [
                    { "kind": "popover", "props": { "minWidth": 220, "offset": 10 }, "children": [
                        { "kind": "view", "props": { "height": 90, "accessibilityId": "row" } },
                    ] },
                ] },
            ] },
        ] },
    }))
    .expect("request");
    let drawing = draw(&request.tree, &layout(&request));
    let row = drawing.targets.last().expect("the popover's row");

    assert_eq!(row.id.as_deref(), Some("row"));
    assert_eq!(row.frame, [12.0, 150.0, 220.0, 90.0]);
}

#[test]
fn a_target_carries_its_touch_border_at_the_scale_it_is_drawn() {
    let request: Request = serde_json::from_value(json!({
        "width": 200.0,
        "height": 200.0,
        "tree": { "kind": "view", "props": {}, "children": [
            { "kind": "view", "props": { "height": 30, "role": "button", "hitSlop": 16 } },
            { "kind": "view", "props": { "height": 30, "role": "button", "hitSlopEdges": [1, 2, 3, 4] } },
            { "kind": "view", "props": { "height": 30, "role": "button", "hitSlop": 8, "scaleFactor": 0.5 } },
            { "kind": "view", "props": { "height": 30, "role": "button" } },
        ] },
    }))
    .expect("request");
    let slops: Vec<[f32; 4]> = draw(&request.tree, &layout(&request))
        .targets
        .iter()
        .map(|target| target.slop)
        .collect();

    assert_eq!(slops, [[16.0; 4], [1.0, 2.0, 3.0, 4.0], [4.0; 4], [0.0; 4]]);
}
