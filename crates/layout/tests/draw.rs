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
    let shapes = draw(&request.tree, &layout(&request));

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
