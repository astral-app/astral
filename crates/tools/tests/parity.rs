use astral_tools::parity::{
    Accepted, Controls, Shown, compare_astral, compare_discord, controls_score, masked, shown,
    unstarted_plugins,
};
use astral_tools::{parity_page, plugin_walk};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn node(id: i64, identifier: &str, props: Value, children: &[Value]) -> Value {
    let mut props = props;

    if !identifier.is_empty() {
        props["accessibilityId"] = json!(identifier);
    }

    json!({ "id": id, "kind": "view", "props": props, "children": children })
}

fn screen(width: i64, title: &str) -> Shown {
    let page = node(
        2_046_820_352,
        "",
        json!({}),
        &[node(
            2_046_820_353,
            "astral.sheet.6.1",
            json!({ "text": title }),
            &[],
        )],
    );
    let composer = node(
        7,
        "composer",
        json!({ "width": width, "text": "private words" }),
        &[],
    );
    let row = node(
        8,
        "navigation.channel:709062739581992971",
        json!({ "height": 40 }),
        &[],
    );
    let friend = node(9, "connection-github-3", json!({ "height": 4 }), &[]);

    shown(1, &node(1, "", json!({}), &[composer, row, friend, page]))
}

#[test]
fn long_numbers_are_masked() {
    assert_eq!(
        masked("navigation.channel:709062739581992971"),
        "navigation.channel:#"
    );
    assert_eq!(
        masked("xp-tabs-control:segment:0"),
        "xp-tabs-control:segment:0"
    );
}

#[test]
fn a_recording_keeps_no_personal_text() {
    let text = serde_json::to_string(&screen(40, "Probe")).unwrap();

    assert!(!text.contains("private words"));
    assert!(!text.contains("709062739581992971"));
    assert!(!text.contains("connection-github"));
    assert!(text.contains("navigation.channel:#"));
    assert!(text.contains("astral.sheet.#.1"));
}

#[test]
fn the_same_screen_scores_full_marks() {
    let (phone, studio) = (screen(40, "Probe"), screen(40, "Probe"));
    let accepted = Accepted::default();

    assert!((compare_astral(&phone, &studio, &accepted).percent() - 100.0).abs() < f64::EPSILON);
    assert!((compare_discord(&phone, &studio, &accepted).percent() - 100.0).abs() < f64::EPSILON);
}

#[test]
fn differences_lower_the_score_and_are_named() {
    let (phone, studio) = (screen(40, "Probe"), screen(32, "Prob"));
    let accepted = Accepted::default();

    assert_eq!(
        compare_discord(&phone, &studio, &accepted).differences,
        ["composer width: phone 40, studio 32"]
    );
    assert_eq!(
        compare_astral(&phone, &studio, &accepted).differences.len(),
        1
    );
}

#[test]
fn an_accepted_difference_does_not_count() {
    let accepted: Accepted = toml::from_str(
        "[[difference]]\ncontrol = \"composer\"\nproperty = \"width\"\nreason = \"why\"\n",
    )
    .unwrap();
    let score = compare_discord(&screen(40, ""), &screen(32, ""), &accepted);

    assert_eq!(score.accepted, 1);
    assert!(score.differences.is_empty());
    assert_eq!(accepted.unexplained(), None);
}

#[test]
fn an_accepted_difference_ends_with_its_recording_or_its_use() {
    let accepted: Accepted = toml::from_str(
        "[[difference]]\ncontrol = \"composer\"\nproperty = \"width\"\nreason = \"why\"\nrecorded_before = \"0.9.0\"\n",
    )
    .unwrap();
    let (phone, studio) = (screen(40, ""), screen(41, ""));
    let old = compare_discord(&phone, &studio, &accepted.for_recording(""));
    let new = compare_discord(&phone, &studio, &accepted.for_recording("0.10.0"));
    let same = compare_discord(&phone, &phone, &accepted);

    assert!(old.differences.is_empty());
    assert_eq!(new.differences.len(), 1);
    assert!(accepted.unneeded([&old].into_iter()).is_empty());
    assert_eq!(accepted.unneeded([&same].into_iter()), ["composer width"]);
}

#[test]
fn a_missing_control_counts_every_property() {
    let score = compare_discord(&screen(40, ""), &Shown::default(), &Accepted::default());

    assert_eq!(score.same, 0);
    assert_eq!(score.total, 4);
}

#[test]
fn plugins_that_do_not_run_are_listed() {
    let status = json!({ "plugins": [
        { "id": "a", "running": true, "failed": false },
        { "id": "b", "running": false, "failed": true, "error": "broken" },
    ]});

    assert_eq!(unstarted_plugins(&status), ["b does not start: broken"]);
}

#[test]
fn a_named_control_counts_once_a_screen_draws_it_or_is_left_out_for_a_reason() {
    let controls: Controls = toml::from_str(
        "named = [\"dm.call\", \"dm.row:\", \"voice.pip\"]\n[left_out]\n\"voice.pip\" = \"no calls\"\n",
    )
    .expect("controls");
    let score = controls_score(&controls, &[b"..dm.row:12..".to_vec()]);
    assert_eq!((score.same, score.total, score.accepted), (1, 2, 1));
    assert_eq!(score.differences, ["dm.call is on no screen"]);
}

#[test]
fn an_error_belongs_to_the_plugin_it_names() {
    let ids = ["astral.names".to_owned(), "astral.names-plus".to_owned()];
    let blamed = |line| plugin_walk::blamed(line, &ids).map(String::as_str);

    assert_eq!(
        blamed("astral.names-plus error: timer: astral.names-plus:3: oh"),
        Some("astral.names-plus")
    );
    assert_eq!(blamed("astral.names: ready"), None);
    assert_eq!(blamed("Failed to load a font"), None);
}

#[test]
fn the_page_lists_scores_plugins_and_reasons() {
    let scores = BTreeMap::from([(
        "open-chat".to_owned(),
        BTreeMap::from([("discord".to_owned(), 99.5)]),
    )]);
    let plugins = BTreeMap::from([(
        "astral.names".to_owned(),
        parity_page::Walked {
            shows: true,
            unsimulated: vec!["astral.ai".to_owned()],
            errors: BTreeMap::from([("iphone".to_owned(), 0), ("android".to_owned(), 2)]),
        },
    )]);
    let names = BTreeMap::from([("astral.names".to_owned(), "Names".to_owned())]);
    let accepted: Accepted =
        toml::from_str("[[difference]]\ncontrol = \"send\"\nreason = \"It is still growing.\"")
            .expect("it parses");
    let controls: Controls =
        toml::from_str("named = []\n[unanswered]\nShop = \"leads to a purchase\"")
            .expect("it parses");
    let pending = BTreeMap::from([("dm".to_owned(), vec!["Options".to_owned()])]);
    let page = parity_page::page(&scores, &plugins, &names, &accepted, &controls, &pending);

    for line in [
        "| Open chat | Discord's nodes, iPhone | 99.5 % |",
        "| Names | Runs | 2 errors | Yes | `astral.ai` |",
        "| `send` | all | It is still growing. | It is fixed |",
        "- Leads to a purchase: `Shop`",
        "- On `dm`: `Options`",
    ] {
        assert!(page.lines().any(|found| found == line), "{line} in {page}");
    }
}
