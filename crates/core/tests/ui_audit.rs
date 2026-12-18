use astral_core::app::ui_audit::{ContrastFailure, audit, contrast, screen_contrast};
use serde_json::json;

fn sheet(items: &serde_json::Value) -> Vec<astral_core::app::ui_audit::Finding> {
    audit("sheet", &json!({ "items": items })).expect("audits")
}

#[test]
fn contrast_matches_the_wcag_formula() {
    assert!((contrast(0xFF00_0000, 0xFFFF_FFFF) - 21.0).abs() < 0.01);
    assert!((contrast(0xFF77_7777, 0xFFFF_FFFF) - 4.48).abs() < 0.01);
}

#[test]
fn flags_an_unlabelled_tappable_icon_with_its_action() {
    let findings = sheet(&json!([{ "type": "icon", "name": "copy", "action": "copy:R" }]));
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("screen readers"));
    assert_eq!(findings[0].needle.as_deref(), Some("copy:R"));
}

#[test]
fn accepts_labelled_icons_and_buttons_with_text() {
    let findings = sheet(&json!([
        { "type": "icon", "name": "copy", "action": "copy", "label": "Copy" },
        { "type": "buttons", "buttons": [{ "label": "Done", "action": "done" }] },
    ]));
    assert_eq!(findings, []);
}

#[test]
fn flags_low_contrast_custom_text_and_names_the_colour() {
    let findings = sheet(&json!([
        { "type": "row", "background": "#ffffff", "items": [{ "type": "text", "text": "light", "color": "#eeeeee" }] },
    ]));
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("#eeeeee on #ffffff"));
    assert_eq!(findings[0].needle.as_deref(), Some("#eeeeee"));
}

#[test]
fn leaves_discord_palette_colours_alone() {
    let findings = sheet(&json!([
        { "type": "text", "text": "Failed", "color": "danger" },
        { "type": "text", "text": "Readable", "color": "#f2f3f5" },
    ]));
    assert_eq!(findings, []);
}

#[test]
fn audits_toasts_too() {
    let findings =
        audit("toast", &json!({ "content": "Saved", "color": "#2b2d31" })).expect("audits");
    assert!(findings.iter().all(|finding| !finding.message.is_empty()));
}

#[test]
fn screen_contrast_outlines_only_unreadable_text_on_its_backdrop() {
    let tree = json!({
        "id": 1,
        "kind": "view",
        "props": { "background": "#ffffffff" },
        "children": [
            { "id": 2, "kind": "text", "props": { "text": "Readable", "color": "#000000ff" }, "children": [] },
            { "id": 3, "kind": "text", "props": { "text": "Faint", "color": "#ddddddff" }, "children": [] },
            {
                "id": 4,
                "kind": "view",
                "props": { "background": "#000000ff" },
                "children": [
                    { "id": 5, "kind": "text", "props": { "text": "Light on dark", "color": "#ddddddff" }, "children": [] },
                    { "id": 6, "kind": "text", "props": { "text": "Big", "color": "#757575ff", "fontSize": 24 }, "children": [] }
                ]
            }
        ]
    });

    assert_eq!(
        screen_contrast(&tree),
        [ContrastFailure {
            node: 3,
            text: "Faint".to_owned(),
            foreground: "#dddddd".to_owned(),
            background: "#ffffff".to_owned(),
            ratio: 1.4,
            needed: 4.5,
        }]
    );
}
