use astral_layout::draw::{draw, parse_color};
use astral_layout::{Request, layout};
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
        "texts": { "1.0": { "widths": [12.0], "line": 18.0 } },
    }))
    .expect("request");
    let shapes = draw(&request.tree, &layout(&request)).shapes;

    assert_eq!(shapes.len(), 2);
    assert_eq!(shapes[0].frame, [10.0, 10.0, 50.0, 20.0]);
    assert_eq!(shapes[0].radius, 8.0);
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

    assert_eq!(
        (gradient.angle, gradient.from, gradient.to),
        (90.0, [1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0])
    );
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
    assert!(label.runs[1].bold);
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
    assert!(drawing.shapes.iter().all(|shape| shape.label.is_none()));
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
