use std::sync::{Arc, Mutex};

use astral_core::settings::model::Page;
use astral_core::settings::pages::commands::answer;
use astral_core::settings::pages::{action, model, search};
use serde_json::{Value, json};

use crate::support::{changed, configure_pages, on_page, reset_pages};

#[test]
fn written_answers_become_what_the_option_takes() {
    assert_eq!(answer(4, " 12 "), Some(json!(12)));
    assert_eq!(answer(4, "twelve"), None);
    assert_eq!(answer(10, "1.5"), Some(json!(1.5)));
    assert_eq!(answer(10, "inf"), None);
    assert_eq!(answer(5, "Yes"), Some(json!(true)));
    assert_eq!(answer(5, "no"), Some(json!(false)));
    assert_eq!(answer(3, "hello"), Some(json!("hello")));
    assert_eq!(answer(3, "  "), None);
}

const FIELD: &str = "everywhere";

fn installed() -> Value {
    let switches: Vec<Value> = (0..12)
        .map(|index| json!({ "key": format!("wide{index}"), "title": format!("Wide row {index}"), "order": index }))
        .chain([json!({ "key": "compact", "title": "Compact bubbles", "subtitle": "Less padding", "on": true, "order": 20 })])
        .collect();

    json!([
        { "id": "astral.bubbles", "name": "Message Bubbles", "description": "Draws bubbles.", "enabled": true, "switches": switches },
        { "id": "astral.quiet", "name": "Quiet", "description": "Mutes sounds.", "enabled": false, "switches": [{ "key": "hidden", "title": "Hidden bubbles" }] },
    ])
}

fn found(query: &str) -> Page {
    search(FIELD, query);
    model("search")
}

fn keys(page: &Page) -> Vec<&str> {
    page.sections
        .iter()
        .flat_map(|section| &section.rows)
        .map(|row| row.key.as_str())
        .collect()
}

#[test]
fn the_astral_page_searches_in_place() {
    on_page("plugins", |_, _| installed());
    configure_pages(core::ptr::null(), "0.0.1");
    let start = model("general");
    let field = start.toolbar.and_then(|toolbar| toolbar.search).unwrap();
    assert_eq!(field.key, FIELD);
    assert_eq!(start.tiles.len(), 3);
    search(FIELD, "compact");
    let results = model("general");
    assert_eq!(results.title, start.title);
    assert!(results.hero.is_none() && results.tiles.is_empty());
    assert!(results.toolbar.is_some());
    assert_eq!(keys(&results), keys(&model("search")));
    assert!(!keys(&results).is_empty());
    search(FIELD, "");
    reset_pages();
}

#[test]
fn one_field_finds_addons_settings_and_pages() {
    let pressed = Arc::new(Mutex::new(Vec::new()));
    let seen = pressed.clone();
    on_page("plugins", |_, _| installed());
    on_page("setSwitch", move |arguments, _| {
        seen.lock().unwrap().push(arguments.clone());
        Value::Null
    });
    configure_pages(core::ptr::null(), "0.0.1");

    assert_eq!(
        keys(&found("")),
        [
            "open:general",
            "open:plugins",
            "open:design",
            "open:marketplace",
            "open:updates"
        ]
    );

    let bubbles = found("bubbles");
    assert_eq!(
        keys(&bubbles)[..2],
        [
            "open:plugin-settings:astral.bubbles",
            "built-in:astral.bubbles/setting.compact"
        ]
    );
    let setting = &bubbles.sections[1].rows[0];
    assert!(setting.on);
    assert_eq!(setting.subtitle, "Message Bubbles");
    assert!(!keys(&bubbles).iter().any(|key| key.contains("hidden")));

    assert_eq!(keys(&found("quiet")), ["open:plugin:astral.quiet"]);
    assert_eq!(keys(&found("developer mode"))[0], "developer-mode");
    assert_eq!(found("wide").sections[0].rows.len(), 8);

    let nothing = found("zzzz");
    assert!(nothing.sections.is_empty() && nothing.empty.is_some());

    let press = |key: &str| action("search", key, changed());
    assert_eq!(press("open:design").as_deref(), Some("design"));
    assert_eq!(
        press("switch.built-in:astral.bubbles/setting.compact"),
        None
    );
    assert_eq!(
        *pressed.lock().unwrap(),
        [json!(["astral.bubbles", "compact", false])]
    );

    search(FIELD, "");
    reset_pages();
}

#[test]
fn another_letter_asks_for_nothing_again() {
    let asked = Arc::new(Mutex::new(Vec::new()));

    for method in ["plugins", "catalog", "themes"] {
        let asked = asked.clone();
        on_page(method, move |_, _| {
            asked.lock().unwrap().push(method);
            if method == "plugins" {
                installed()
            } else {
                Value::Null
            }
        });
    }

    configure_pages(core::ptr::null(), "0.0.1");
    let asked = || std::mem::take(&mut *asked.lock().unwrap());

    for route in ["plugins", "marketplace", "updates"] {
        model(route);
        let mut lists = asked();
        let count = lists.len();
        lists.dedup();
        assert_eq!(lists.len(), count, "{route} asked twice: {lists:?}");
    }

    search(FIELD, "b");
    model("general");
    assert!(!asked().is_empty());
    search(FIELD, "bu");
    assert!(!keys(&model("general")).is_empty());
    assert!(asked().is_empty());
    search(FIELD, "");
    reset_pages();
}
