use astral_service::sync::{
    Bucket, Document, Install, KINDS, KindDocument, MAX_INSTALLS, MAX_STORAGE_STORE_BYTES, State,
    Stores, Themes, TooLarge, empty_document, iso_time, keep_bundles, keep_settings, keep_storage,
    keep_themes, normalize_install_url, sealed_problem, sealed_text, stored_document,
    strip_document, unfit_settings,
};

use astral_sync_format::Put;

use serde_json::json;

fn install(id: &str, url: &str) -> Install {
    Install {
        id: id.into(),
        url: url.into(),
        enabled: true,
    }
}

fn with_plugins(installs: Vec<Install>) -> Document {
    let mut document = empty_document();
    document.addons.insert(
        "plugins".into(),
        KindDocument {
            installs,
            applied: None,
        },
    );

    document
}

fn bucket(value: serde_json::Value) -> Bucket {
    value.as_object().unwrap().clone()
}

#[test]
fn install_urls_lose_credentials_and_fragments() {
    assert_eq!(
        normalize_install_url("https://user:pass@astral.llc/p/manifest.toml#top").as_deref(),
        Some("https://astral.llc/p/manifest.toml")
    );
    assert!(normalize_install_url("file:///etc/passwd").is_none());
    assert!(normalize_install_url("not a url").is_none());
}

#[test]
fn bad_installs_are_dropped_and_the_last_duplicate_wins() {
    let document = with_plugins(vec![
        install("astral.a", "https://astral.llc/a1"),
        install("bad id!", "https://astral.llc/x"),
        install("astral.b", "ftp://astral.llc/b"),
        install("astral.a", "https://astral.llc/a2"),
    ]);
    let stripped = strip_document(&document).unwrap();
    assert_eq!(
        stripped.addons["plugins"].installs,
        vec![install("astral.a", "https://astral.llc/a2")]
    );
}

#[test]
fn applied_must_name_a_synced_install_and_plugins_have_none() {
    let mut document = empty_document();
    document.addons.insert(
        "themes".into(),
        KindDocument {
            installs: vec![install("t", "https://astral.llc/t")],
            applied: Some("t".into()),
        },
    );
    document.addons.insert(
        "icon-packs".into(),
        KindDocument {
            installs: vec![],
            applied: Some("missing".into()),
        },
    );
    document.addons.insert(
        "plugins".into(),
        KindDocument {
            installs: vec![install("p", "https://astral.llc/p")],
            applied: Some("p".into()),
        },
    );
    let stripped = strip_document(&document).unwrap();
    assert_eq!(stripped.addons["themes"].applied.as_deref(), Some("t"));
    assert_eq!(stripped.addons["icon-packs"].applied, None);
    assert_eq!(stripped.addons["plugins"].applied, None);
}

#[test]
fn only_the_core_store_and_synced_addon_stores_are_kept() {
    let mut document = with_plugins(vec![install("astral.a", "https://astral.llc/a")]);
    document.settings.insert(
        "astral".into(),
        bucket(json!({
            "language": "de",
            "safe-mode": true,
            "developer-mode": true,
            "keep-screen": true,
            "icon-pack": "lucide",
            "sound-pack": "example",
        })),
    );
    document
        .settings
        .insert("astral.a".into(), bucket(json!({ "on": true })));
    document
        .settings
        .insert("astral.unknown".into(), bucket(json!({ "on": true })));
    document
        .settings
        .insert("astral::cache".into(), bucket(json!({ "x": 1 })));
    document
        .settings
        .insert("plugins".into(), bucket(json!({ "x": 1 })));
    let stripped = strip_document(&document).unwrap();
    let names: Vec<_> = stripped.settings.keys().cloned().collect();
    assert_eq!(names, vec!["astral", "astral.a"]);
    assert_eq!(
        stripped.settings["astral"],
        bucket(json!({ "language": "de", "sound-pack": "example" }))
    );
}

#[test]
fn values_nested_too_deep_are_dropped() {
    let mut deep = json!(1);

    for _ in 0..10 {
        deep = json!({ "n": deep });
    }

    let mut document = empty_document();
    document.settings.insert(
        "astral".into(),
        bucket(json!({ "deep": deep, "shallow": 1 })),
    );
    let stripped = strip_document(&document).unwrap();
    assert_eq!(stripped.settings["astral"], bucket(json!({ "shallow": 1 })));
}

#[test]
fn too_many_installs_are_refused_not_cut() {
    let installs = (0..=MAX_INSTALLS)
        .map(|index| install(&format!("p{index}"), "https://astral.llc/p"))
        .collect();
    assert!(matches!(
        strip_document(&with_plugins(installs)),
        Err(TooLarge(_))
    ));
}

#[test]
fn every_kind_but_empty_bundles_is_present_after_stripping() {
    let stripped = strip_document(&Document::default()).unwrap();
    let missing: Vec<&str> = KINDS
        .into_iter()
        .filter(|kind| !stripped.addons.contains_key(*kind))
        .collect();
    assert_eq!(missing, ["bundles"]);
}

#[test]
fn times_read_as_iso_dates() {
    assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso_time(1_796_765_018_578), "2026-12-08T21:23:38.578Z");
    assert_eq!(iso_time(951_782_400_000), "2000-02-29T00:00:00.000Z");
}

fn with_saved(storage: serde_json::Value) -> Document {
    let mut document = with_plugins(vec![install("astral.a", "https://astral.llc/a")]);
    document.storage = Some(serde_json::from_value(storage).unwrap());

    document
}

#[test]
fn saved_data_is_kept_only_for_synced_plugins() {
    let document = with_saved(json!({
        "astral.a": { "list": [1], "gone": null },
        "astral.unknown": { "list": [1] },
    }));
    let stripped = strip_document(&document).unwrap();
    assert_eq!(
        serde_json::to_value(stripped.storage).unwrap(),
        json!({ "astral.a": { "list": [1] } })
    );
}

#[test]
fn an_older_client_does_not_erase_saved_data() {
    let stored = with_saved(json!({ "astral.a": { "list": [1] } })).storage;
    let older = with_plugins(vec![install("astral.a", "https://astral.llc/a")]);
    let mut older = strip_document(&Document {
        storage: None,
        ..older
    })
    .unwrap();
    assert_eq!(older.storage, None);
    keep_storage(&mut older, stored.as_ref()).unwrap();
    assert_eq!(older.storage, stored);

    let mut without_plugin = strip_document(&Document::default()).unwrap();
    keep_storage(&mut without_plugin, stored.as_ref()).unwrap();
    assert_eq!(without_plugin.storage, Some(Stores::new()));
}

#[test]
fn saved_data_over_the_limit_is_refused() {
    let text = "x".repeat(MAX_STORAGE_STORE_BYTES);
    assert!(matches!(
        strip_document(&with_saved(json!({ "astral.a": { "list": text } }))),
        Err(TooLarge(_))
    ));
}

fn with_theme(id: &str) -> Document {
    let mut document = Document::default();
    document.themes = Some(Themes::from([(
        id.to_owned(),
        json!({ "id": id, "name": "Mine", "colors": {} }),
    )]));
    document.kind_mut("themes").applied = Some(id.to_owned());

    document
}

#[test]
fn a_theme_of_your_own_can_be_the_applied_one() {
    let stripped = strip_document(&with_theme("custom-2")).unwrap();
    assert_eq!(stripped.kind("themes").applied.as_deref(), Some("custom-2"));
    assert_eq!(stripped.themes.unwrap().len(), 1);

    let foreign = strip_document(&with_theme("ember")).unwrap();
    assert_eq!(foreign.kind("themes").applied, None);
    assert_eq!(foreign.themes, Some(Themes::new()));
}

#[test]
fn an_older_client_does_not_erase_your_themes() {
    let stored = strip_document(&with_theme("custom")).unwrap();
    let mut older = strip_document(&Document::default()).unwrap();
    keep_themes(&mut older, &stored);
    assert_eq!(older.themes, stored.themes);
    assert_eq!(older.kind("themes").applied.as_deref(), Some("custom"));
}

fn with_bundle(applied: Option<&str>) -> Document {
    let mut document = empty_document();
    document.addons.insert(
        "bundles".into(),
        KindDocument {
            installs: vec![install("campfire", "https://astral.llc/campfire/")],
            applied: applied.map(str::to_owned),
        },
    );

    document
}

#[test]
fn a_bundle_syncs_which_of_its_parts_are_in_use() {
    let applied = "font-pack:campfire,sound-pack:gone,script:campfire,theme:campfire";
    let stripped = strip_document(&with_bundle(Some(applied))).unwrap();
    assert_eq!(
        stripped.addons["bundles"].applied.as_deref(),
        Some("font-pack:campfire,theme:campfire")
    );
}

#[test]
fn a_document_without_bundles_leaves_them_out() {
    let stripped = strip_document(&empty_document()).unwrap();
    assert!(!stripped.addons.contains_key("bundles"));
}

#[test]
fn an_older_client_keeps_the_bundles_it_does_not_know() {
    let stored = with_bundle(Some("font-pack:campfire,theme:campfire"));
    let mut sent = empty_document();
    sent.addons.remove("bundles");
    sent.addons.insert(
        "themes".into(),
        KindDocument {
            installs: vec![install("ember", "https://astral.llc/ember")],
            applied: Some("ember".into()),
        },
    );
    let mut stripped = strip_document(&sent).unwrap();
    keep_bundles(&mut stripped, &stored);

    assert_eq!(
        stripped.addons["bundles"].installs,
        stored.addons["bundles"].installs
    );
    assert_eq!(
        stripped.addons["bundles"].applied.as_deref(),
        Some("font-pack:campfire")
    );

    let mut never_had_any = strip_document(&sent).unwrap();
    keep_bundles(&mut never_had_any, &empty_document());
    assert_eq!(never_had_any.kind("bundles"), KindDocument::default());
}

fn with_settings(settings: serde_json::Value) -> Document {
    let mut document = with_plugins(vec![install("a", "https://example.com/a/")]);
    document.settings.insert("a".into(), bucket(settings));

    document
}

#[test]
fn settings_that_do_not_fit_keep_the_stored_copy_and_are_named() {
    let stored = with_settings(json!({"note": "old", "color": 1}));
    let too_large = with_settings(json!({"note": "x".repeat(70 * 1024), "color": 2}));
    let mut document = strip_document(&too_large).unwrap();
    let unfit = unfit_settings(&too_large, &document);

    assert_eq!(unfit, vec!["a".to_owned()]);
    keep_settings(&mut document, &too_large, &stored, &unfit).unwrap();
    assert_eq!(document.settings, stored.settings);

    let too_deep = with_settings(json!({"note": [[[[[[[[[[1]]]]]]]]]], "color": 2}));
    let mut document = strip_document(&too_deep).unwrap();
    let unfit = unfit_settings(&too_deep, &document);
    keep_settings(&mut document, &too_deep, &stored, &unfit).unwrap();
    assert_eq!(
        document.settings["a"],
        bucket(json!({"note": "old", "color": 2}))
    );
}

#[test]
fn settings_that_fit_are_not_named() {
    let sent = with_settings(json!({"color": 2}));
    assert!(unfit_settings(&sent, &strip_document(&sent).unwrap()).is_empty());
}

#[test]
fn an_answer_says_nothing_new_to_older_clients_unless_it_has_to() {
    let answer = json!(State {
        revision: 1,
        updated_at: None,
        document: empty_document(),
        skipped: vec![],
        deleted: false,
        sealed: None,
    });
    assert!(answer.get("sealed").is_none());
    assert!(answer.get("skipped").is_none());
    assert!(answer.get("deleted").is_none());

    let older: Put =
        serde_json::from_value(json!({"revision": 1, "document": empty_document()})).unwrap();
    assert!(!older.restart);
}

#[test]
fn a_stored_document_that_cannot_be_read_is_an_error() {
    let text =
        serde_json::to_string(&with_plugins(vec![install("a", "https://a.example/a")])).unwrap();

    assert!(stored_document(&text).is_ok());
    assert!(stored_document(&text[..text.len() / 2]).is_err());
}

fn sealed_put(document: &serde_json::Value) -> Put {
    serde_json::from_value(json!({"revision": 1, "document": document, "sealed": "c2VhbGVk"}))
        .unwrap()
}

#[test]
fn sealed_data_comes_with_nothing_readable_beside_it() {
    let sealed = sealed_put(&json!({}));
    assert!(sealed_problem(&sealed, "c2VhbGVk").is_none());
    assert!(sealed_problem(&sealed, "").is_some());
    assert!(sealed_problem(&sealed, r#"{"theme":"dark"}"#).is_some());

    let leaking = json!(with_plugins(vec![install("a", "https://a.example/a")]));
    assert!(sealed_problem(&sealed_put(&leaking), "c2VhbGVk").is_some());
}

#[test]
fn a_service_too_old_to_know_sealed_data_refuses_it() {
    let sent = json!(sealed_put(&json!({})));

    assert!(sent.get("document").is_none());
    assert_eq!(sent["sealed"], "c2VhbGVk");
}

#[test]
fn a_sealed_row_starts_the_way_the_database_recognizes() {
    assert!(
        sealed_text("c2VhbGVk")
            .unwrap()
            .starts_with(r#"{"sealed":"#)
    );

    let readable = serde_json::to_string(&empty_document()).unwrap();
    assert!(!readable.starts_with(r#"{"sealed":"#));
}
