use std::collections::BTreeSet;
use std::path::PathBuf;

use astral_core::lua::callbacks::handlers;
use astral_phone::silence::{Again, Question, Replay, Silence, Stop, explain, leading_to};
use astral_phone::walk::{Walk, Way, walk};
use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

const PLUGIN: &str = "studio.quiet";
const NOW_MS: f64 = 1_790_000_000_000.0;
const PERMISSIONS: &str = r#""events.gateway", "gateway", "ui.patch", "ui.toasts""#;

fn phone_with(name: &str, source: &str, permissions: &str) -> (Simulator, PathBuf) {
    let root = std::env::temp_dir().join(format!("astral-quiet-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("plugins").join(PLUGIN);
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");
    std::fs::write(
        folder.join("manifest.toml"),
        format!(
            "schema = 1\nid = \"{PLUGIN}\"\nname = \"Quiet\"\nversion = \"1.0.0\"\ndescription = \"Does nothing.\"\nmain = \"main.lua\"\npermissions = [{permissions}]\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"
        ),
    )
    .expect("a manifest");
    std::fs::write(folder.join("main.lua"), source).expect("a plugin");
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
    simulator.keep_journal(true);
    simulator.boot();
    simulator.tick(NOW_MS);

    (simulator, root)
}

fn typing() -> Again {
    Again::Gateway {
        event: json!({ "op": 0, "t": "TYPING_START", "d": { "channel_id": "5", "user_id": "7" } }),
    }
}

fn asked(name: &str, source: &str, permissions: &str, deeds: Vec<Again>) -> Silence {
    let (mut simulator, root) = phone_with(name, source, permissions);
    let explained = asked_of(&mut simulator, source, deeds);
    let _ = std::fs::remove_dir_all(root);

    explained
}

fn asked_of(simulator: &mut Simulator, source: &str, deeds: Vec<Again>) -> Silence {
    let handler = handlers(source).pop().expect("a callback");
    let ends_there = !deeds.is_empty();

    explain(
        simulator,
        &Question {
            plugin: PLUGIN.to_owned(),
            at: handler.at,
            call: handler.call,
            replay: Replay {
                deeds,
                ends_there,
                missed: Vec::new(),
            },
        },
    )
    .expect("an explanation")
}

fn only_stop(explained: Silence) -> Stop {
    match explained {
        Silence::Ran {
            times: 1, stops, ..
        } => stops.into_iter().next().expect("a stop"),
        other => panic!("{other:#?}"),
    }
}

#[test]
fn an_early_return_names_its_line_and_values() {
    let source = "local fn on_event(event)\n\tlocal channel = { type = 5 }\n\tif channel.type != 0 then\n\t\treturn\n\tend\n\tastral.ui.toast('hi')\nend\nastral.events.on(astral.Event.Gateway, on_event, { 'TYPING_START' })";
    let stop = only_stop(asked("early", source, PERMISSIONS, vec![typing()]));
    assert_eq!(
        (stop.line, stop.side, stop.returned),
        (Some(3), true, Some(4))
    );
    let compared = stop.compared.first().expect("what it compared");
    assert_eq!(
        (
            compared.text.as_str(),
            compared.left.as_str(),
            compared.right.as_str()
        ),
        ("channel.type != 0", "5", "0")
    );
}

#[test]
fn a_helper_that_said_no_shows_what_it_compared() {
    let source = "local fn is_mine(event)\n\treturn event.data.user_id == '8'\nend\nastral.events.on(astral.Event.Gateway, fn(event)\n\tif is_mine(event) then\n\t\tastral.ui.toast('hi')\n\tend\nend)";
    let stop = only_stop(asked("helper", source, PERMISSIONS, vec![typing()]));
    assert_eq!(
        (stop.line, stop.side, stop.returned),
        (Some(5), false, None)
    );
    assert_eq!(stop.compared[0].left, "\"7\"");
    assert_eq!(stop.compared[0].right, "\"8\"");
}

#[test]
fn a_callback_that_did_its_work_lists_the_calls() {
    let source = "astral.events.on(astral.Event.Gateway, fn(event)\n\tastral.ui.toast('hi')\nend)";

    match asked("worked", source, PERMISSIONS, vec![typing()]) {
        Silence::Ran { calls, error, .. } => {
            assert_eq!(calls.get("ui.toast"), Some(&1), "{calls:?}");
            assert_eq!(error, None);
        }
        other => panic!("{other:#?}"),
    }
}

#[test]
fn a_registration_behind_a_false_condition_is_found() {
    let source = "local count = 2\nif count > 3 then\n\tastral.events.on(astral.Event.Gateway, fn(event) print(event) end)\nend\nlocal other = count == 2";

    match asked("unregistered", source, PERMISSIONS, vec![typing()]) {
        Silence::Unregistered {
            function: None,
            stop: Some(stop),
        } => {
            assert_eq!((stop.line, stop.side), (Some(2), false));
            assert_eq!(stop.compared[0].left, "2");
        }
        other => panic!("{other:#?}"),
    }
}

#[test]
fn a_registration_in_a_function_nobody_called_is_found() {
    let source = "local fn setup()\n\tastral.events.on(astral.Event.Gateway, fn(event) print(event) end)\nend";
    assert_eq!(
        asked("uncalled", source, PERMISSIONS, vec![typing()]),
        Silence::Unregistered {
            function: Some(1),
            stop: None
        }
    );
}

#[test]
fn a_missing_permission_is_named() {
    let source = "astral.ui.patch({ id = 'message.' }, |node| -> {})";

    match asked("permission", source, "\"events.gateway\"", Vec::new()) {
        Silence::Failed { message } => assert!(message.contains("ui.patch"), "{message}"),
        other => panic!("{other:#?}"),
    }
}

#[test]
fn an_event_nobody_sent_is_told_from_the_one_that_came() {
    let source =
        "astral.events.on(astral.Event.Gateway, fn(event) print(event) end, { 'MESSAGE_CREATE' })";
    assert_eq!(
        asked("unheard", source, PERMISSIONS, vec![typing()]),
        Silence::Unheard {
            event: "gateway".to_owned(),
            types: BTreeSet::from(["MESSAGE_CREATE".to_owned()]),
            heard: BTreeSet::from(["TYPING_START".to_owned()]),
            before: 0,
        }
    );
}

#[test]
fn a_mistyped_selector_gets_the_closest_name_on_screen() {
    let source = "astral.ui.patch({ id = 'compsoer' }, fn(node) return {} end)";

    let (mut simulator, root) = phone_with("selector", source, PERMISSIONS);
    let chat = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/web/public/screens/flow.bin"
    );
    simulator
        .add_screen("flow", &std::fs::read(chat).expect("a captured screen"))
        .expect("a screen");
    simulator.tick(NOW_MS + 50.0);
    let explained = asked_of(&mut simulator, source, vec![typing()]);
    let _ = std::fs::remove_dir_all(root);

    match explained {
        Silence::Unmatched {
            prefix, nearest, ..
        } => {
            assert_eq!(prefix, "compsoer");
            assert!(
                nearest
                    .as_deref()
                    .is_some_and(|name| name.starts_with("composer")),
                "{nearest:?}"
            );
        }
        other => panic!("{other:#?}"),
    }
}

#[test]
fn what_happened_on_one_phone_can_happen_on_another() {
    let source = "astral.events.on(astral.Event.Gateway, fn(event)\n\tif event.data.content != 'open' then return end\n\tastral.ui.toast('hi')\nend, { 'MESSAGE_CREATE' })";
    let (mut simulator, root) = phone_with("journal", source, PERMISSIONS);
    let person = simulator.facts()["people"][0]["id"]
        .as_str()
        .expect("a person")
        .to_owned();
    simulator
        .act_as(&json!({ "user": person, "kind": "message", "content": "closed" }))
        .expect("a message");
    simulator.tick(NOW_MS + 50.0);
    let moments = json!(simulator.journal().list(0));
    let moment = moments
        .as_array()
        .into_iter()
        .flatten()
        .find(|moment| moment["cause"]["kind"] == "person")
        .and_then(|moment| moment["id"].as_u64())
        .expect("the moment");
    let replay = leading_to(simulator.journal(), moment).expect("a replay");
    assert!(replay.ends_there);
    let sent: Replay = serde_json::from_str(&json!(replay).to_string()).expect("the same replay");
    let stop = only_stop(asked("elsewhere", source, PERMISSIONS, sent.deeds));
    assert_eq!(stop.compared[0].left, "\"closed\"");
    let _ = std::fs::remove_dir_all(root);
}

fn walked(name: &str, source: &str, deeds: Vec<Again>) -> Walk {
    let (mut simulator, root) = phone_with(name, source, PERMISSIONS);
    let ends_there = !deeds.is_empty();

    let way = Way {
        plugin: PLUGIN.to_owned(),
        replay: Replay {
            deeds,
            ends_there,
            missed: Vec::new(),
        },
    };

    let walked = walk(&mut simulator, &way).expect("a walk");
    let _ = std::fs::remove_dir_all(root);

    walked
}

fn ran<'a>(walk: &Walk, source: &'a str) -> Vec<(&'a str, usize)> {
    walk.ran
        .iter()
        .map(|ran| {
            let rest = &source[ran.at..];
            let end = rest.find(['\n', ';']).unwrap_or(rest.len());

            (&rest[..end], ran.runs)
        })
        .collect()
}

#[test]
fn a_walk_shows_the_branch_not_taken_and_what_was_compared() {
    let source = "local seen = 0\nastral.events.on(astral.Event.Gateway, fn(event)\n\tseen += 1; local who = event.data.user_id\n\tif who == '8' then\n\t\tastral.ui.toast('hi')\n\telseif event.bot then\n\t\tastral.ui.toast('bot')\n\tend\n\tseen += 1\nend, { 'TYPING_START' })";
    let deeds = || vec![typing(), typing()];
    let way = walked("walk", source, deeds());
    let taken = ran(&way, source);

    assert_eq!(
        taken,
        [
            ("seen += 1", 1),
            ("local who = event.data.user_id", 1),
            ("if who == '8' then", 1),
            ("seen += 1", 1),
        ],
        "only the last event counts"
    );

    let [first, second] = way.checked.as_slice() else {
        panic!("{way:#?}");
    };

    assert_eq!((first.line, first.yes, first.no), (4, 0, 1));
    assert_eq!(first.compared[0].left, "\"7\"");
    assert_eq!(first.compared[0].right, "\"8\"");
    assert_eq!(
        (second.line, second.no, second.value.as_str()),
        (6, 1, "nil")
    );
    assert!(second.compared.is_empty());

    let named = way.values.iter().find(|line| line.line == 4);
    assert_eq!(named.expect("line 4").values[0].value, "\"7\"");

    let stop = only_stop(asked("walk-why", source, PERMISSIONS, deeds()));
    assert_eq!((stop.line, stop.side), (Some(second.line), false));
}

#[test]
fn a_walk_without_a_deed_shows_the_start_and_its_mistake() {
    let source = "local list = nil\nprint('a')\nprint(list.name)\nprint('b')";
    let way = walked("walk-start", source, Vec::new());
    assert_eq!(ran(&way, source).len(), 3);
    let mistake = way.error.expect("the mistake");
    assert!(mistake.contains(":3:"), "{mistake}");
}
