use astral_service::api::origin_allowed;
use astral_service::playground::{Collection, Plugin, State, merge};
use serde_json::{Map, Value, json};

const NOW: f64 = 1_800_000_000_000.0;

fn named(name: &str) -> Map<String, Value> {
    let mut rest = Map::new();
    rest.insert("name".into(), json!(name));

    rest
}

fn plugin(id: &str, name: &str, updated: f64) -> Plugin {
    Plugin {
        id: id.into(),
        updated,
        rest: named(name),
    }
}

fn collection(id: &str, updated: f64, plugins: Vec<Plugin>) -> Collection {
    Collection {
        id: id.into(),
        updated,
        plugins,
        rest: named(id),
    }
}

fn state(collections: Vec<Collection>) -> State {
    State {
        collections,
        deleted: Default::default(),
    }
}

#[test]
fn the_newer_copy_of_a_plugin_wins_from_either_side() {
    let laptop = state(vec![collection(
        "c",
        1.0,
        vec![plugin("a", "laptop", 5.0), plugin("b", "old", 1.0)],
    )]);
    let phone = state(vec![collection(
        "c",
        1.0,
        vec![plugin("a", "phone", 3.0), plugin("b", "new", 4.0)],
    )]);
    let merged = merge(&laptop, &phone, NOW);
    let names: Vec<_> = merged.collections[0]
        .plugins
        .iter()
        .map(|plugin| plugin.rest["name"].clone())
        .collect();
    assert_eq!(names, vec![json!("laptop"), json!("new")]);
}

#[test]
fn plugins_and_collections_only_one_side_has_are_kept() {
    let laptop = state(vec![collection("c", 1.0, vec![plugin("a", "a", 1.0)])]);
    let phone = state(vec![
        collection("c", 1.0, vec![plugin("b", "b", 1.0)]),
        collection("d", 1.0, vec![]),
    ]);
    let merged = merge(&laptop, &phone, NOW);
    assert_eq!(merged.collections.len(), 2);
    assert_eq!(merged.collections[0].plugins.len(), 2);
}

#[test]
fn a_deletion_beats_older_copies_but_not_later_edits() {
    let mut laptop = state(vec![collection("c", 1.0, vec![])]);
    laptop.deleted.insert("a".into(), NOW - 10.0);
    laptop.deleted.insert("b".into(), NOW - 10.0);
    let phone = state(vec![collection(
        "c",
        1.0,
        vec![
            plugin("a", "stale", NOW - 20.0),
            plugin("b", "edited", NOW - 5.0),
        ],
    )]);
    let merged = merge(&laptop, &phone, NOW);
    let ids: Vec<_> = merged.collections[0]
        .plugins
        .iter()
        .map(|plugin| plugin.id.as_str())
        .collect();
    assert_eq!(ids, vec!["b"]);
    assert_eq!(merged.deleted.len(), 2);
}

#[test]
fn old_tombstones_are_forgotten() {
    let mut laptop = state(vec![]);
    laptop
        .deleted
        .insert("gone".into(), NOW - 100.0 * 86_400_000.0);
    assert!(merge(&laptop, &state(vec![]), NOW).deleted.is_empty());
}

#[test]
fn unknown_fields_survive_a_round_trip() {
    let text = r#"{"collections":[{"id":"c","updated":1,"name":"Mine","expanded":true,"plugins":[{"id":"p","updated":2,"name":"P","source":"print(1)","layout":{"version":1,"positions":{}}}]}],"deleted":{}}"#;
    let parsed: State = serde_json::from_str(text).unwrap();
    let merged = merge(&parsed, &State::default(), NOW);
    let back: Value = serde_json::to_value(&merged).unwrap();
    assert_eq!(
        back["collections"][0]["plugins"][0]["source"],
        json!("print(1)")
    );
    assert_eq!(back["collections"][0]["expanded"], json!(true));
}

#[test]
fn only_the_site_and_local_previews_may_call_it() {
    assert!(origin_allowed("https://astral.llc"));
    assert!(origin_allowed("http://localhost:4317"));
    assert!(!origin_allowed("https://evil.example"));
}

#[test]
fn an_addon_moved_to_another_collection_leaves_the_one_it_was_in() {
    let moved = state(vec![
        collection("from", 5.0, vec![]),
        collection("to", 5.0, vec![plugin("a", "moved", 5.0)]),
    ]);
    let stored = state(vec![
        collection("from", 1.0, vec![plugin("a", "before", 1.0)]),
        collection("to", 1.0, vec![]),
    ]);

    for merged in [merge(&moved, &stored, NOW), merge(&stored, &moved, NOW)] {
        assert!(merged.collections[0].plugins.is_empty());
        assert_eq!(merged.collections[1].plugins, [plugin("a", "moved", 5.0)]);
    }
}
