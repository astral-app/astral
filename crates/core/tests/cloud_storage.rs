use std::collections::BTreeSet;

use astral_core::app::cloud::merge::{Action, Document};

use astral_core::app::cloud::storage_merge::{
    LocalStores, Stores, agreed_stores, hold_stores, merge_stores, pull_base,
};

use astral_core::lua::plugins::package::synced_storage_of;

use astral_sync_format::MAX_STORAGE_STORE_BYTES;
use serde_json::{Value, json};

const PLUGIN: &str = "astral.gif-collections";

fn stores(value: &Value) -> Stores {
    if value.is_null() {
        return Stores::new();
    }

    let store = json!({ "saved": value })
        .as_object()
        .cloned()
        .expect("store");
    Stores::from([(PLUGIN.to_owned(), store)])
}

fn local(value: &Value) -> LocalStores {
    let store = json!({ "saved": value })
        .as_object()
        .cloned()
        .expect("store");

    LocalStores {
        stores: Stores::from([(PLUGIN.to_owned(), store)]),
        removed: BTreeSet::new(),
    }
}

fn save(value: Option<Value>) -> Action {
    Action::SetStorage {
        plugin: PLUGIN.to_owned(),
        key: "saved".to_owned(),
        value,
    }
}

fn merged(base: &Value, mine: &Value, theirs: &Value) -> Value {
    merge_stores(&stores(base), &local(mine), &stores(theirs))
        .stores
        .get(PLUGIN)
        .map_or(Value::Null, |store| store["saved"].clone())
}

#[test]
fn collections_changed_on_two_devices_keep_both_changes() {
    let base = json!([{ "name": "cats", "gifs": ["a", "b"] }]);
    let mine = json!([{ "name": "cats", "gifs": ["new", "a", "b"] }]);
    let theirs = json!([{ "name": "cats", "gifs": ["b"] }, { "name": "dogs", "gifs": [] }]);
    let both = json!([{ "name": "cats", "gifs": ["new", "b"] }, { "name": "dogs", "gifs": [] }]);

    assert_eq!(merged(&base, &mine, &theirs), both);
    assert_eq!(merged(&both, &both, &both), both);
}

#[test]
fn unnamed_rules_edited_on_two_devices_keep_their_places() {
    let rule = |find: &str, replace: &str| json!({ "find": find, "replace": replace });
    let rules = |list: Vec<Value>| json!({ "stringRules": list, "regexRules": [] });

    assert_eq!(
        merged(
            &rules(vec![rule("a", "1"), rule("b", "1")]),
            &rules(vec![rule("a", "2"), rule("b", "1")]),
            &rules(vec![rule("a", "1"), rule("b", "3")]),
        ),
        rules(vec![rule("a", "2"), rule("b", "3")])
    );
}

#[test]
fn an_item_deleted_here_but_edited_elsewhere_stays() {
    let base = json!([{ "name": "hi", "text": "1" }, { "name": "bye", "text": "1" }]);
    let mine = json!([]);
    let theirs = json!([{ "name": "hi", "text": "2" }, { "name": "bye", "text": "1" }]);

    assert_eq!(
        merged(&base, &mine, &theirs),
        json!([{ "name": "hi", "text": "2" }])
    );
}

#[test]
fn a_device_without_the_data_takes_it_instead_of_deleting_it() {
    let saved = json!(["a"]);
    let result = merge_stores(&stores(&saved), &local(&Value::Null), &stores(&saved));
    assert_eq!(result.stores, stores(&saved));
    assert_eq!(result.actions, vec![save(Some(saved))]);
}

#[test]
fn cleared_data_is_deleted_everywhere() {
    let saved = json!(["a"]);
    let mut cleared = local(&Value::Null);
    cleared
        .removed
        .insert((PLUGIN.to_owned(), "saved".to_owned()));
    let here = merge_stores(&stores(&saved), &cleared, &stores(&saved));
    assert!(here.stores.is_empty());
    assert!(here.actions.is_empty());

    let elsewhere = merge_stores(&stores(&saved), &local(&saved), &here.stores);
    assert!(elsewhere.stores.is_empty());
    assert_eq!(elsewhere.actions, vec![save(None)]);
}

#[test]
fn a_plugin_this_device_lacks_keeps_its_cloud_data() {
    let cloud = stores(&json!(["a"]));
    let result = merge_stores(&cloud, &LocalStores::default(), &cloud);
    assert_eq!(result.stores, cloud);
    assert!(result.actions.is_empty());
    assert!(agreed_stores(&cloud, &cloud, &LocalStores::default(), &[], &[]).is_empty());
}

#[test]
fn data_that_does_not_fit_leaves_the_cloud_copy_alone() {
    let cloud = stores(&json!(["a"]));
    let mine = local(&json!(["a", "x".repeat(MAX_STORAGE_STORE_BYTES)]));
    let result = merge_stores(&cloud, &mine, &cloud);
    assert_eq!(result.stores, cloud);
    assert_eq!(result.skipped, [PLUGIN]);
    assert!(result.actions.is_empty());
    assert_eq!(
        agreed_stores(&cloud, &Stores::new(), &mine, &result.skipped, &[]),
        Stores::new()
    );
}

#[test]
fn a_download_replaces_known_data_and_keeps_what_the_cloud_never_had() {
    let mine = local(&json!(["mine"]));

    let pull = |base: &Stores, cloud: &Stores| {
        merge_stores(&pull_base(base, &mine.stores, cloud), &mine, cloud).actions
    };

    assert!(pull(&Stores::new(), &Stores::new()).is_empty());
    assert_eq!(pull(&mine.stores, &Stores::new()), vec![save(None)]);
    assert_eq!(
        pull(&Stores::new(), &stores(&json!(["theirs"]))),
        vec![save(Some(json!(["theirs"])))]
    );
}

#[test]
fn a_document_without_the_field_reads_as_a_service_that_cannot_store_it() {
    let old: Document = serde_json::from_value(json!({ "addons": {}, "settings": {} })).unwrap();
    assert_eq!(old.storage, None);
    assert!(
        serde_json::to_value(Document::empty())
            .unwrap()
            .get("storage")
            .is_none()
    );
}

#[test]
fn manifests_name_the_keys_they_sync() {
    let keys = |text: &str| synced_storage_of(&toml::from_str(text).unwrap());
    assert_eq!(
        keys("synced_storage = ['b', 'a', 'b', '', 4]"),
        ["a", "b"].map(str::to_owned)
    );
    assert!(keys("storage_kb = 4").is_empty());
}

#[test]
fn message_logger_syncs_nothing_it_saved() {
    let manifest = crate::support::repository().join("packages/addons/plugins/message-logger");
    let text = std::fs::read_to_string(manifest.join("manifest.toml")).unwrap();
    assert!(synced_storage_of(&toml::from_str(&text).unwrap()).is_empty());
}

#[test]
fn a_plugin_on_older_data_leaves_the_cloud_and_the_agreement_alone() {
    let (agreed, cloud) = (stores(&json!(["old"])), stores(&json!({ "new": true })));
    let merged = merge_stores(&agreed, &LocalStores::default(), &cloud);
    assert_eq!(merged.stores, cloud);
    assert!(merged.actions.is_empty());

    let mut base = agreed_stores(&cloud, &agreed, &LocalStores::default(), &[], &[]);
    hold_stores(&mut base, &agreed, &[PLUGIN.to_owned()]);
    assert_eq!(base, agreed);
}
