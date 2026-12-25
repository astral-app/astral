use astral_layout::Tree;
use astral_layout::css::{style, styles};
use serde_json::json;

fn tree(value: serde_json::Value) -> Tree {
    serde_json::from_value(value).expect("a tree")
}

#[test]
fn a_column_gets_flex_and_its_paint() {
    let node = tree(json!({
        "kind": "view",
        "props": {"padding": [16, 8, 16, 8], "background": "#111214", "radius": 12, "gap": 4},
    }));

    assert_eq!(
        style(&node),
        "display:flex;flex-direction:column;flex-shrink:0;position:relative;min-width:0;min-height:0;gap:4px;padding:8px 16px 8px 16px;background-color:#111214;border-radius:12px"
    );
}

#[test]
fn an_absolute_centered_node_is_pinned_and_shifted() {
    let node = tree(json!({
        "kind": "view",
        "props": {"absolute": true, "gravity": "center|top", "margin": [0, 10, 0, 0], "width": 40},
    }));

    assert_eq!(
        style(&node),
        "display:flex;flex-direction:column;flex-shrink:0;position:relative;position:absolute;left:0px;top:10px;left:50%;translate:-50% 0;min-width:0;min-height:0;width:40px"
    );
}

#[test]
fn text_is_clamped_and_coloured() {
    let node = tree(json!({
        "kind": "text",
        "props": {"maxLines": 2, "fontSize": 14, "fontWeight": 600, "color": "#fff", "flex": 1},
    }));

    assert_eq!(
        style(&node),
        "flex-shrink:0;position:relative;min-width:0;min-height:0;flex:1 1 0;font-size:14px;font-weight:600;color:#fff;display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:2;overflow:hidden"
    );
}

#[test]
fn a_packed_gradient_becomes_rgb_stops() {
    let node = tree(json!({
        "kind": "view",
        "props": {"backgroundGradient": [0xff_ff_00_00_u32, 0x80_00_00_ff_u32], "backgroundGradientAxis": "horizontal"},
    }));

    assert!(style(&node).contains(
        "background-image:linear-gradient(90deg, rgb(255 0 0 / 1), rgb(0 0 255 / 0.5019607843137255))"
    ));
}

#[test]
fn styles_follow_the_navigator_s_current_screen() {
    let root = tree(json!({
        "kind": "navigator",
        "props": {"index": 1},
        "children": [
            {"kind": "view", "props": {"background": "red"}},
            {"kind": "view", "props": {"background": "blue"}, "children": [{"kind": "text"}]},
        ],
    }));
    let styles = styles(&root);

    assert_eq!(styles.keys().collect::<Vec<_>>(), ["", "0", "0.0"]);
    assert!(styles["0"].contains("background-color:blue"));
}

#[test]
fn a_raised_child_stays_inside_its_parent() {
    let parent: Tree = serde_json::from_value(serde_json::json!({
        "kind": "view",
        "children": [{ "kind": "view", "props": { "zIndex": 1 } }],
    }))
    .expect("a tree");
    let raised = &parent.children[0];

    assert!(style(&parent).contains("isolation:isolate"));
    assert!(style(raised).contains("z-index:1"));
    assert!(!style(raised).contains("isolation"));
}
