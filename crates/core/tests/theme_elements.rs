use astral_core::lua::host::theme_elements;
use astral_core::plugins::themes::theme_style;

use astral_core::wire::abi::{
    AstralNodePatch, PATCH_BACKGROUND, PATCH_BORDER, PATCH_HIDDEN, PATCH_PADDING, PATCH_RADIUS,
};

use serde_json::{Value, json};

fn themed(rules: &Value) -> Vec<theme_elements::ElementRule> {
    let style = theme_style(&json!({ "elements": rules }), &Value::Null, &Value::Null);
    theme_elements::parse(&style["elements"])
}

#[test]
fn theme_elements_restyle_nodes_by_element_id() {
    let rules = themed(&json!([
        { "id": "chat-input", "background": "#202030", "radius": 18, "padding": [4, 8, 4, 8] },
        { "id": "send-button", "within": "chat-input", "border_color": "#ff8800" },
        { "id": "gift-button", "hidden": true },
        { "id": "tab", "exact": true, "radius": 4 },
        { "id": "ignored-without-style" },
        { "background": "#000000" }
    ]));

    assert_eq!(rules.len(), 4);
    assert!(theme_elements::set(rules));

    let mut input = AstralNodePatch::default();
    assert!(theme_elements::apply("chat-input", "view", &mut input));
    assert_eq!(
        input.fields,
        PATCH_BACKGROUND | PATCH_RADIUS | PATCH_PADDING
    );
    assert_eq!(input.background, 0xFF20_2030);
    assert!((input.radius - 18.0).abs() < f64::EPSILON);
    assert_eq!(input.padding, [4.0, 8.0, 4.0, 8.0]);

    let mut scoped = AstralNodePatch::default();
    assert!(theme_elements::apply(
        "within:chat-input\u{1d}send-button",
        "view",
        &mut scoped
    ));
    assert_eq!(scoped.fields, PATCH_BORDER);
    assert_eq!(scoped.border_color, 0xFFFF_8800);
    assert!((scoped.border_width - 1.0).abs() < f64::EPSILON);

    let mut outside = AstralNodePatch::default();
    assert!(!theme_elements::apply("send-button", "view", &mut outside));
    assert_eq!(outside.fields, 0);

    let mut gift = AstralNodePatch::default();
    assert!(theme_elements::apply("gift-button", "view", &mut gift));
    assert_eq!(gift.fields, PATCH_HIDDEN);

    let mut tab = AstralNodePatch::default();
    assert!(theme_elements::apply("tab", "view", &mut tab));
    assert_eq!(tab.fields, PATCH_RADIUS);
    assert!(!theme_elements::apply("tab-label", "view", &mut tab));

    assert_eq!(
        theme_elements::prefixes(),
        [
            "chat-input",
            "within:chat-input\u{1d}send-button",
            "gift-button",
            "tab"
        ]
    );

    assert!(theme_elements::set(Vec::new()));
    assert!(theme_elements::prefixes().is_empty());
}

#[test]
fn white_text_does_not_turn_a_dark_grey_white() {
    let raw =
        json!({ "WHITE": "#ffffff", "GREY": "#4e5058", "SLATE": "#4d505b", "INK": "#28282d" });
    let tokens = json!({
        "HEADER_TINT": { "dark": ["WHITE", 1], "light": ["GREY", 1] },
        "MUTED": { "dark": ["SLATE", 1], "ash": ["GREY", 1] },
        "TEXT": { "dark": ["WHITE", 1], "light": ["INK", 1] }
    });
    let style = theme_style(
        &json!({ "colors": { "#ffffff": "#fdf6e1" } }),
        &raw,
        &tokens,
    );

    assert_eq!(style["from"], json!([0xFF28_282D_u32, 0xFFFF_FFFF_u32]));
}
