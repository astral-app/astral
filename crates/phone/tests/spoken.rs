use astral_phone::spoken::{Said, Spoken, spoken};
use serde_json::{Value, json};

fn node(id: i64, kind: &str, props: Value, children: Vec<Value>) -> Value {
    json!({"id": id, "kind": kind, "props": props, "children": children})
}

fn text(id: i64, words: &str) -> Value {
    node(id, "text", json!({"text": words}), Vec::new())
}

fn button(id: i64, label: &str) -> Value {
    let props = json!({"role": "button", "accessibilityLabel": label});
    node(id, "view", props, Vec::new())
}

fn shown(said: Option<&Said>) -> Value {
    said.map_or(Value::Null, |said| serde_json::to_value(said).unwrap())
}

fn silent(tree: &Value) -> Spoken {
    spoken(tree, &[], &[])
}

#[test]
fn a_button_says_its_label_or_the_words_inside_it() {
    let mut labelled = button(2, "Send");
    labelled["children"] = json!([text(3, "icon")]);
    let plain = node(
        4,
        "view",
        json!({"role": "button"}),
        vec![text(5, "Add"), text(6, "Friend")],
    );
    let said = silent(&node(1, "view", json!({}), vec![labelled, plain]));

    assert_eq!(
        shown(said.get(&2)),
        json!({"role": "button", "name": "Send", "stop": true, "order": 1})
    );
    assert_eq!(said[&4].name.as_deref(), Some("Add, Friend"));
    assert!(said[&5].hidden);
}

#[test]
fn a_view_that_answers_a_press_is_a_button_and_text_beside_it_is_read() {
    let row = node(3, "view", json!({}), vec![text(4, "general")]);
    let tree = node(1, "view", json!({}), vec![text(2, "Channels"), row]);
    let said = spoken(&tree, &[3], &[]);

    assert_eq!(
        shown(said.get(&3)),
        json!({"role": "button", "name": "general", "stop": true, "order": 2})
    );
    assert_eq!(shown(said.get(&2)), json!({}));
}

#[test]
fn a_view_behind_buttons_is_no_button_unless_it_can_be_held() {
    let backdrop = node(1, "view", json!({}), vec![button(2, "Inside")]);

    assert!(!spoken(&backdrop, &[1, 2], &[])[&1].stop);
    assert_eq!(
        shown(spoken(&backdrop, &[1, 2], &[1]).get(&1)),
        json!({"role": "button", "name": "Inside", "stop": true, "order": 0})
    );
}

#[test]
fn states_reach_the_roles_that_can_carry_them() {
    let toggle = json!({"role": "switch", "accessibilityChecked": false});
    let tab = json!({"role": "tab", "accessibilitySelected": true});
    let row = json!({
        "role": "button",
        "accessibilitySelected": true,
        "accessibilityDisabled": true,
        "accessibilityHint": "Opens it",
    });
    let slider = json!({"value": 2, "steps": 5});

    let said = silent(&node(
        1,
        "view",
        json!({}),
        vec![
            node(2, "view", toggle, Vec::new()),
            node(3, "view", tab, Vec::new()),
            node(4, "view", row, Vec::new()),
            node(5, "slider", slider, Vec::new()),
        ],
    ));

    assert_eq!(said[&2].checked, Some(false));
    assert_eq!(said[&3].selected, Some(true));
    assert_eq!(said[&3].checked, None);
    assert_eq!(said[&4].disabled, Some(true));
    assert_eq!(said[&4].hint.as_deref(), Some("Opens it"));
    assert_eq!(
        shown(said.get(&5))["slider"],
        json!({"value": 2.0, "steps": 5.0})
    );
}

#[test]
fn what_a_sheet_covers_and_what_is_hidden_is_silent() {
    let below = node(2, "view", json!({}), vec![button(3, "Below")]);
    let hidden = json!({"role": "button", "accessibilityHidden": true});
    let sheet = node(
        4,
        "sheet",
        json!({}),
        vec![button(5, "Inside"), node(6, "view", hidden, Vec::new())],
    );
    let said = silent(&node(1, "view", json!({}), vec![below, sheet]));

    assert_eq!(said.keys().copied().collect::<Vec<_>>(), [1, 4, 5]);
    assert!(said[&5].stop);
}

#[test]
fn only_the_page_a_navigator_shows_speaks_and_a_field_says_its_placeholder() {
    let field = node(3, "input", json!({"placeholder": "Message"}), Vec::new());
    let said = silent(&node(
        1,
        "navigator",
        json!({}),
        vec![button(2, "Old"), field],
    ));

    assert!(!said.contains_key(&2));
    assert_eq!(
        shown(said.get(&3)),
        json!({"name": "Message", "stop": true, "order": 1})
    );

    let first = node(
        1,
        "navigator",
        json!({"index": 0}),
        vec![button(2, "Old"), button(3, "New")],
    );
    assert!(silent(&first).contains_key(&2));
}

#[test]
fn a_linked_text_inside_a_named_view_stays_audible() {
    let props = json!({"on": ["linkPress"], "spans": [{"text": "See "}, {"text": "this", "link": "https://a.b"}]});
    let linked = node(2, "text", props, Vec::new());
    let named = json!({"accessibilityLabel": "Message"});
    let said = silent(&node(1, "view", named, vec![linked, text(3, "plain")]));

    assert!(!said[&2].hidden);
    assert_eq!(said[&2].order, Some(1));
    assert!(said[&3].hidden);
}
