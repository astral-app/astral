use astral_core::app::local_addon_words::{sorted, spec, understood};
use astral_core::app::local_addons::{Action, Kind, LocalAddon, Place, read};
use serde_json::{Value, json};

fn made(part: &str, wish: &str, answer: &Value) -> Option<LocalAddon> {
    understood(part, wish, &answer.to_string())
}

fn incoming(wish: &str, changes: &Value) -> Option<LocalAddon> {
    let mut answer = json!({
        "person": "", "channel": "", "words": [], "place": "anywhere", "actions": ["vibrate"],
    });

    for (key, value) in changes.as_object().expect("an object") {
        answer[key] = value.clone();
    }

    made("incoming", wish, &answer)
}

#[test]
fn a_wish_about_messages_becomes_an_addon() {
    let addon = incoming(
        "hide messages from Kevin in #General about golf",
        &json!({ "person": "Kevin", "channel": "#general", "words": ["golf"], "actions": ["hide"] }),
    )
    .expect("an addon");

    assert_eq!(addon.kind, Kind::Incoming);
    assert_eq!(addon.actions, [Action::Hide]);
    assert_eq!(
        (addon.person.as_str(), addon.channel.as_str()),
        ("Kevin", "general")
    );
    assert_eq!(addon.words, ["golf"]);
    assert!(addon.on);
    assert_eq!(
        addon.summary(),
        "When Kevin writes · Only in #general · Only with one of these words: golf · Hide the message"
    );
}

#[test]
fn what_the_user_never_said_is_left_out() {
    let addon = incoming(
        "buzz when I get a dm",
        &json!({ "person": "Cem", "words": ["party"], "place": "direct_messages" }),
    )
    .expect("an addon");

    assert!(addon.person.is_empty() && addon.words.is_empty());
    assert_eq!(addon.place, Place::DirectMessages);
}

#[test]
fn hiding_needs_a_choice_and_never_hides_everything() {
    assert_eq!(incoming("hide all", &json!({ "actions": ["hide"] })), None);
    let both = incoming(
        "hide golf",
        &json!({ "words": ["golf"], "actions": ["hide", "chime"] }),
    );
    assert_eq!(both.expect("an addon").actions, [Action::Chime]);
}

#[test]
fn what_a_phone_must_not_do_by_itself_is_refused() {
    for action in ["reply", "delete", "translate", "other"] {
        assert_eq!(
            incoming("answer Ana", &json!({ "actions": [action] })),
            None
        );
    }

    let daily = json!({ "time": "08:00", "actions": ["send_message"], "text": "Hi" });
    assert_eq!(made("every_day", "send hi at 8", &daily), None);
}

#[test]
fn sent_messages_change_only_by_words_from_the_wish() {
    let replace = |find: &str, text: &str| {
        made(
            "outgoing",
            "write brb as be right back",
            &json!({ "change": "replace", "find": find, "text": text }),
        )
    };

    let addon = replace("brb", "be right back").expect("an addon");
    assert_eq!(
        (addon.find.as_str(), addon.text.as_str()),
        ("brb", "be right back")
    );
    assert_eq!(replace("the", "be right back"), None);
    assert_eq!(replace("brb", "brb"), None);

    let small = json!({ "change": "lowercase", "find": "", "text": "lowercase" });
    let small = made("outgoing", "all lowercase", &small).expect("an addon");
    assert!(small.text.is_empty());
}

#[test]
fn buttons_need_something_of_the_message_and_days_need_a_time() {
    let button = |text: &str| {
        made(
            "button",
            "copy it",
            &json!({ "action": "copy", "text": text, "label": "Copy" }),
        )
    };
    assert!(button("{name}: {message}").is_some());
    assert_eq!(button("hide the gift button"), None);

    let day = |time: &str| {
        made(
            "every_day",
            "drink at 9",
            &json!({ "time": time, "actions": ["notify"], "text": "Drink" }),
        )
    };
    assert!(day("21:00").is_some());
    assert_eq!(day("24:00"), None);
    assert_eq!(day("9pm"), None);
}

#[test]
fn a_synced_addon_is_checked_like_a_new_one() {
    let addon = incoming("buzz for Ana", &json!({ "person": "Ana" })).expect("an addon");
    let saved = Value::String(serde_json::to_string(&addon).expect("saved"));
    let again = read("1", &saved).expect("the same addon");

    assert_eq!(
        again,
        LocalAddon {
            id: "1".into(),
            ..addon
        }
    );

    let broken = [
        json!({ "kind": "incoming", "actions": ["hide"] }),
        json!({ "kind": "outgoing", "actions": ["notify"], "text": "x" }),
        json!({ "kind": "every_day", "actions": ["notify"], "text": "x", "time": "no" }),
        json!({ "kind": "new kind", "actions": ["notify"] }),
    ];

    for broken in broken {
        assert_eq!(read("1", &Value::String(broken.to_string())), None);
    }
}

#[test]
fn the_model_is_asked_only_for_what_an_addon_can_be() {
    assert_eq!(sorted(r#"{"kind":"looks"}"#).as_deref(), Some("looks"));
    assert_eq!(sorted(r#"{"kind":"button"}"#).as_deref(), Some("button"));
    assert_eq!(sorted(r#"{"kind":"weather"}"#), None);

    let (rules, sort) = spec("sort");
    assert!(rules.contains("-> looks"));

    for kind in sort["schema"]["properties"]["kind"]["enum"]
        .as_array()
        .expect("kinds")
        .iter()
        .filter_map(Value::as_str)
        .filter(|kind| *kind != "looks")
    {
        let (rules, spec) = spec(kind);
        assert!(
            !rules.is_empty() && spec["schema"]["properties"].is_object(),
            "{kind}"
        );
    }
}

#[test]
fn the_row_on_astrals_page_opens_them() {
    let destination = astral_core::settings::pages::action(
        "general",
        "local-addons",
        std::sync::Arc::new(|| {}),
    );

    assert_eq!(destination.as_deref(), Some("local-addons"));
}
