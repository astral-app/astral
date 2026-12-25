use astral_core::app::tweak_words::{instructions, picked, schema};
use astral_core::app::tweaks::{ELEMENTS, Tweak, element, read, rules, with, written};
use astral_core::lua::host::theme_elements;
use astral_core::wire::abi::{AstralNodePatch, PATCH_HIDDEN, PATCH_TEXT_SCALE};
use serde_json::json;

fn tweak(code: &str) -> Tweak {
    Tweak::from_code(code).expect(code)
}

#[test]
fn a_change_becomes_a_rule_for_every_id_of_its_element() {
    let list = [tweak("call_button:hide"), tweak("usernames:bigger")];

    assert_eq!(
        rules(&list),
        json!([
            { "id": "dm.call", "hidden": true },
            { "id": "dm-call-button", "hidden": true },
            { "id": "message.author:", "text_scale": 1.25 },
        ])
    );
}

#[test]
fn every_listed_change_has_words_and_changes_something() {
    for element in &ELEMENTS {
        for change in element.changes() {
            let tweak = Tweak::new(element.name, &change).expect("a listed change");
            let parsed = theme_elements::parse(&rules(std::slice::from_ref(&tweak)));

            assert!(!parsed.is_empty(), "{}", tweak.code());
            assert!(!tweak.title().contains(['{', '_']), "{}", tweak.title());
        }
    }
}

#[test]
fn what_nobody_could_do_without_cannot_be_hidden() {
    for name in ["messages", "channels", "direct_messages", "usernames"] {
        assert!(element(name).is_some());
        assert_eq!(Tweak::new(name, "hide"), None);
    }
}

#[test]
fn the_models_answer_counts_only_inside_the_fixed_lists() {
    let answer = |part: &str, change: &str, color: &str| {
        picked(&json!({ "part": part, "change": change, "color": color }).to_string())
    };

    assert_eq!(
        answer("gift_button", "hide", "none"),
        Some(tweak("gift_button:hide"))
    );
    assert_eq!(
        answer("usernames", "color", "red"),
        Some(tweak("usernames:color.red"))
    );
    assert_eq!(answer("usernames", "color", "none"), None);
    assert_eq!(answer("none", "hide", "none"), None);
    assert_eq!(answer("send_button", "hide", "none"), None);
    assert_eq!(picked("Hide it"), None);

    let parts = schema()["properties"]["part"]["enum"].to_string();
    assert!(parts.contains("gift_button"));
    assert!(instructions().contains("- gift_button: "));
}

#[test]
fn a_new_change_replaces_only_what_it_contradicts() {
    let list = with(
        vec![tweak("usernames:bigger")],
        tweak("usernames:color.red"),
    );
    let list = with(list, tweak("usernames:smaller"));
    let codes: Vec<String> = list.iter().map(Tweak::code).collect();

    assert_eq!(codes, ["usernames:color.red", "usernames:smaller"]);
}

#[test]
fn changes_survive_saving_and_one_turned_off_draws_nothing() {
    let off = Tweak {
        on: false,
        ..tweak("gift_button:hide")
    };

    let saved = written(std::slice::from_ref(&off));

    assert_eq!(read(&saved), [off]);
    assert_eq!(rules(&read(&saved)), json!([]));
    assert!(read(&json!([{ "change": "gone_button:hide" }, 4])).is_empty());
}

#[test]
fn own_changes_win_over_the_theme_and_outlive_it() {
    let theme = json!([{ "id": "composer.gift", "text_scale": 2.0 }]);
    theme_elements::set(theme_elements::parse(&theme));
    theme_elements::set_own(theme_elements::parse(&rules(&[tweak("gift_button:hide")])));

    let mut both = AstralNodePatch::default();
    assert!(theme_elements::apply("composer.gift", "view", &mut both));
    assert_eq!(both.fields, PATCH_HIDDEN | PATCH_TEXT_SCALE);

    theme_elements::set(Vec::new());
    let mut own = AstralNodePatch::default();
    assert!(theme_elements::apply("composer.gift", "view", &mut own));
    assert_eq!(own.fields, PATCH_HIDDEN);

    theme_elements::set_own(Vec::new());
    assert!(theme_elements::prefixes().is_empty());
}
