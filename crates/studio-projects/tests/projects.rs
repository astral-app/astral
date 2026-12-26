use astral_studio_projects::answer;
use astral_studio_projects::merge::{State, merge};
use serde_json::{Value, json};

const NOW: f64 = 1_800_000_000_000.0;

fn ask(question: Value) -> Value {
    let answered: Value = serde_json::from_str(&answer(&question.to_string())).unwrap();
    assert!(answered.get("error").is_none(), "{answered}");
    answered["value"].clone()
}

fn addon(id: &str, updated: f64) -> Value {
    json!({ "id": id, "name": id, "source": format!("{id}@{updated}"), "updated": updated })
}

fn state(projects: &[(&str, f64, Vec<Value>)], deleted: Value) -> State {
    let collections: Vec<Value> = projects
        .iter()
        .map(|(id, updated, plugins)| {
            json!({ "id": id, "name": id, "expanded": true, "updated": updated, "plugins": plugins })
        })
        .collect();
    serde_json::from_value(json!({ "collections": collections, "deleted": deleted })).unwrap()
}

fn shape(state: &State) -> Vec<(String, Vec<String>)> {
    state
        .collections
        .iter()
        .map(|project| {
            let sources = project
                .plugins
                .iter()
                .map(|plugin| plugin.rest["source"].as_str().unwrap().to_owned())
                .collect();
            (project.id.clone(), sources)
        })
        .collect()
}

#[test]
fn the_order_comes_from_the_project_that_changed_last() {
    let ours = state(
        &[("p", NOW, vec![addon("a", 1.0), addon("b", 1.0)])],
        json!({}),
    );
    let theirs = state(
        &[("p", NOW + 1.0, vec![addon("b", 1.0), addon("a", 1.0)])],
        json!({}),
    );
    let expected = [("p".to_owned(), vec!["b@1".to_owned(), "a@1".to_owned()])];
    assert_eq!(shape(&merge(&ours, &theirs, NOW)), expected);
    assert_eq!(shape(&merge(&theirs, &ours, NOW)), expected);
}

#[test]
fn copies_changed_in_the_same_millisecond_end_up_the_same_on_both_sides() {
    let ours = state(&[("p", NOW, vec![addon("a", NOW)])], json!({}));
    let mut theirs = ours.clone();
    theirs.collections[0].plugins[0]
        .rest
        .insert("source".into(), json!("other"));
    assert_eq!(
        shape(&merge(&ours, &theirs, NOW)),
        shape(&merge(&theirs, &ours, NOW))
    );
}

#[test]
fn our_folded_projects_stay_folded() {
    let mut ours = state(&[("p", NOW, vec![])], json!({}));
    ours.collections[0]
        .rest
        .insert("expanded".into(), json!(false));
    let theirs = state(&[("p", NOW + 1.0, vec![])], json!({}));
    let merged = merge(&ours, &theirs, NOW);
    assert_eq!(merged.collections[0].rest["expanded"], json!(false));
}

#[test]
fn a_write_keeps_what_another_tab_saved_and_the_page_s_own_choices() {
    let saved = json!({
        "collections": [{ "id": "p", "updated": 1, "plugins": [addon("a", 1.0), addon("b", 1.0)] }],
        "open": null,
        "worn": { "theme": "old" },
    });
    let held = json!({
        "projects": [{ "id": "p", "name": "P", "expanded": true, "updated": 2.0, "addons": [addon("a", 2.0)] }],
        "open": { "project": "p", "addon": "a" },
        "deleted": {},
        "worn": { "theme": "new" },
    });
    let text = ask(json!({ "ask": "write", "held": held }));
    let changed = ask(json!({
        "ask": "change",
        "saved": saved.to_string(),
        "change": { "kind": "projects", "text": text },
        "now_ms": NOW,
    }));
    let read = ask(json!({ "ask": "read", "text": changed }));
    let sources: Vec<_> = read["projects"][0]["addons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|addon| addon["source"].clone())
        .collect();
    assert_eq!(sources, ["a@2", "b@1"]);
    assert_eq!(read["open"], json!({ "project": "p", "addon": "a" }));
    assert_eq!(read["worn"], json!({ "theme": "new" }));
}

#[test]
fn a_damaged_file_never_stops_a_write() {
    let text = r#"{"collections":[]}"#;
    let change = json!({ "kind": "projects", "text": text });
    let ask_with = |saved: Value| {
        ask(json!({ "ask": "change", "saved": saved, "change": change, "now_ms": NOW }))
    };
    assert_eq!(ask_with(json!("{\"collec")), json!(text));
    assert_eq!(ask_with(Value::Null), json!(text));
    assert_eq!(
        ask(json!({ "ask": "read", "text": "{\"collec" })),
        Value::Null
    );
}

#[test]
fn an_odd_value_costs_itself_and_not_the_projects() {
    let text = json!({
        "collections": [
            { "id": "p", "name": 7, "updated": null, "plugins": [addon("a", 1.0), { "name": "no id" }] },
            null,
        ],
        "open": { "collection": "p" },
        "deleted": null,
        "worn": { "theme": null },
    });
    let read = ask(json!({ "ask": "read", "text": text.to_string() }));
    assert_eq!(read["projects"][0]["addons"].as_array().unwrap().len(), 1);
    assert_eq!(read["projects"].as_array().unwrap().len(), 1);
    assert_eq!(read["open"], Value::Null);
}

#[test]
fn projects_from_before_every_kind_and_bundles_open_as_they_were_meant() {
    let mut bundle = addon("b", 1.0);
    bundle["kind"] = json!("theme");
    bundle["parts"] = json!({ "theme": { "id": "t", "name": "Night" } });
    let text = json!({ "collections": [
        { "id": "c", "name": "My plugins", "plugins": [addon("p", 1.0), bundle] },
    ] });
    let read = ask(json!({ "ask": "read", "text": text.to_string() }));
    let project = &read["projects"][0];
    assert_eq!(project["name"], json!("My addons"));
    assert_eq!(project["expanded"], json!(true));
    assert_eq!(project["addons"][1]["kind"], json!("bundle"));

    let cloud = ask(json!({ "ask": "cloud", "projects": read["projects"], "deleted": {} }));
    assert_eq!(
        cloud["collections"][0]["plugins"][1]["kind"],
        json!("theme")
    );
    assert!(cloud["collections"][0]["plugins"][0].get("kind").is_none());
}

#[test]
fn an_addon_or_project_lands_in_front_of_another_or_at_the_end() {
    let shelves = json!([
        { "id": "p", "addons": ["a", "b"] },
        { "id": "q", "addons": ["c"] },
    ]);
    let addon = |id: &str, project: &str, before: Value| {
        ask(json!({
            "ask": "move_addon", "shelves": shelves, "id": id, "project": project, "before": before,
        }))
    };
    assert_eq!(
        addon("a", "q", json!("c")),
        json!([{ "id": "p", "addons": ["b"] }, { "id": "q", "addons": ["a", "c"] }])
    );
    assert_eq!(addon("a", "p", Value::Null)[0]["addons"], json!(["b", "a"]));
    assert_eq!(addon("a", "gone", Value::Null), Value::Null);
    assert_eq!(addon("gone", "q", Value::Null), Value::Null);
    assert_eq!(addon("a", "p", json!("a")), Value::Null);

    let project = |id: &str, before: Value| {
        ask(json!({ "ask": "move_project", "shelves": shelves, "id": id, "before": before }))
    };
    assert_eq!(project("q", json!("p"))[0]["id"], json!("q"));
    assert_eq!(project("p", Value::Null)[1]["id"], json!("p"));
    assert_eq!(project("p", json!("p")), Value::Null);
}

#[test]
fn versions_are_newest_first_and_the_oldest_goes() {
    let mut versions = json!({ "other": [{ "at": 1, "source": "kept" }] });

    for at in 0..45 {
        versions = ask(json!({
            "ask": "keep_version", "versions": versions, "addon": "a", "version": { "at": at },
        }));
    }

    let kept = versions["a"].as_array().unwrap();
    assert_eq!(kept.len(), 40);
    assert_eq!(kept[0]["at"], json!(44));
    assert_eq!(versions["other"][0]["source"], json!("kept"));
}

#[test]
fn a_replaced_version_tells_whether_only_this_studio_has_it() {
    let question = |synced: Value| {
        json!({
            "ask": "adopt",
            "projects": [{ "id": "p", "name": "P", "expanded": true, "updated": 1.0, "addons": [addon("a", 1.0)] }],
            "deleted": {},
            "open": { "project": "p", "addon": "a" },
            "theirs": state(&[("p", 1.0, vec![]), ("q", 2.0, vec![addon("a", 2.0)])], json!({})),
            "seen": { "a": [1.0] },
            "synced": synced,
            "now_ms": NOW,
        })
    };
    let adopted = ask(question(json!({})));
    assert_eq!(adopted["open"], json!({ "project": "q", "addon": "a" }));
    assert_eq!(adopted["replaced"][0]["addon"]["source"], json!("a@1"));
    assert_eq!(adopted["replaced"][0]["unseen"], json!(true));
    assert_eq!(
        ask(question(json!({ "a": 1.0 })))["replaced"][0]["unseen"],
        json!(false)
    );
    assert_eq!(
        ask(question(Value::Null))["replaced"][0]["unseen"],
        json!(false)
    );
}
