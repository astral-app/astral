use astral_tools::e2e::{find, matches, press_target};
use serde_json::json;

#[test]
fn identifier_locators_match_exactly_or_by_prefix() {
    let node = json!({"identifier": "chat.input", "text": "Message #development"});
    assert!(matches(&node, "id:chat.input"));
    assert!(matches(&node, "id:chat.*"));
    assert!(!matches(&node, "id:chat"));
}

#[test]
fn text_locators_match_text_or_label() {
    let node = json!({"label": "Settings", "text": "Message #development"});
    assert!(matches(&node, "text:#development"));
    assert!(matches(&node, "Settings"));
    assert!(!matches(&node, "text:general"));
}

#[test]
fn find_searches_every_descendant() {
    let tree = json!({"type": "view", "children": [
        {"type": "view", "children": [{"type": "text", "text": "My Account"}]}
    ]});
    assert!(find(&tree, "My Account"));
    assert!(!find(&tree, "id:anything"));
}

#[test]
fn recorded_presses_become_press_steps_with_pauses() {
    use astral_tools::e2e::{RecordedPress, scenario_text};
    let text = scenario_text(
        "open settings",
        &[
            RecordedPress {
                identifier: "settings.tab".into(),
                seconds_before: 0.2,
            },
            RecordedPress {
                identifier: "settings.astral".into(),
                seconds_before: 2.5,
            },
        ],
    );
    assert_eq!(
        text,
        "name = \"open settings\"\n\n[[steps]]\npress = \"settings.tab\"\n\n[[steps]]\npause = 2.5\n\n[[steps]]\npress = \"settings.astral\"\n"
    );
}

#[test]
fn page_locators_match_astral_settings_rows() {
    use astral_tools::e2e::page_has;
    let page = json!({"title": "Design", "sections": [{"rows": [{"key": "theme-editor", "title": "Customize theme"}]}]});
    assert!(page_has(&page, "text:Customize theme"));
    assert!(page_has(&page, "id:theme-*"));
    assert!(!page_has(&page, "text:Fonts"));
}

#[test]
fn a_press_by_text_finds_the_control_around_it() {
    let tree = json!({"identifier": "page", "children": [
        {"identifier": "one", "children": [{"text": "Add a Server"}]},
        {"identifier": "two", "children": [{"text": "Add"}]}
    ]});
    assert_eq!(press_target(&tree, "text:Add").as_deref(), Some("two"));
    assert_eq!(press_target(&tree, "text:Server").as_deref(), Some("one"));
    assert_eq!(press_target(&tree, "text:Remove"), None);
    assert_eq!(press_target(&tree, "two").as_deref(), Some("two"));
}
