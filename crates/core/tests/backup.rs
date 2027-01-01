use std::time::Duration;

use astral_core::lua::plugins::database::{Cell, copy, execute, path, query};
use astral_core::plugins::backup::{KINDS, MAX_BACKUP, TOO_LARGE, export, import, resolve};
use astral_core::plugins::on_disk::{Kept, Places};
use astral_core::plugins::storage::Storage;
use astral_core::settings::store::Store;
use serde_json::json;

#[test]
fn backups_round_trip_settings_and_plugin_values() {
    let root = std::env::temp_dir().join(format!("astral-backup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut source = Store::new(root.join("source.toml"), Duration::ZERO);
    source.load();
    source.set("astral", "theme", json!("mana"));
    source.set("astral", "enabledPlugin", json!("skip"));
    source.set("astral", "scale", json!(1.25));
    source.set("plugins", "astral.bubbles.setting.color", json!("#112233"));
    source.set("plugins", "astral.bubbles.setting.radius", json!(16));
    let plugins = json!([
        {"id": "astral.bubbles", "enabled": true, "bundled": true, "switches": [{"key": "color"}, {"key": "radius"}, {"key": "unset"}]},
        {"id": "astral.local", "enabled": false, "switches": []}
    ]);
    let themes = json!([{"id": "discord", "bundled": true}, {"id": "mana"}]);
    let source_storage = Storage::open(&root.join("source.sqlite").to_string_lossy(), 1 << 20);
    source_storage.set(
        "astral.bubbles",
        "pinned",
        &json!({"ids": ["1", "2"], "count": 2}),
    );
    let installed = json!({"plugins": plugins, "themes": themes});
    let text = export(&mut source, &source_storage, None, "0.0.1", &installed).text;
    assert!(text.contains("[plugins.\"astral.bubbles\".storage"));
    assert!(!text.contains("enabledPlugin"));
    let mut target = Store::new(root.join("target.toml"), Duration::ZERO);
    target.load();
    let target_storage = Storage::open(&root.join("target.sqlite").to_string_lossy(), 1 << 20);
    let restored = import(
        &mut target,
        &target_storage,
        None,
        text.as_bytes(),
        &json!({}),
    )
    .unwrap();
    assert_eq!(
        target_storage.get("astral.bubbles", "pinned"),
        Some(json!({"ids": ["1", "2"], "count": 2}))
    );
    assert!(restored.installs.is_empty());
    assert_eq!(restored.unlisted.len(), 2);
    assert!(restored.sources.is_empty());
    assert_eq!(
        target.get_string("astral", "theme").as_deref(),
        Some("mana")
    );
    assert_eq!(target.get("astral", "scale"), Some(json!(1.25)));
    assert_eq!(target.get("astral", "enabledPlugin"), None);
    assert_eq!(
        target.get("plugins", "astral.bubbles.setting.color"),
        Some(json!("#112233"))
    );
    assert_eq!(
        target.get("plugins", "astral.bubbles.setting.radius"),
        Some(json!(16))
    );
    assert!(target.get_boolean("plugins", "astral.bubbles.enabled", false));
    assert!(!target.get_boolean("plugins", "astral.local.enabled", true));
    assert_eq!(
        import(
            &mut target,
            &target_storage,
            None,
            b"format = 2",
            &json!({})
        )
        .err(),
        Some("not an astral backup")
    );
    std::fs::remove_dir_all(root).unwrap();
}

fn backup_stores(name: &str) -> (std::path::PathBuf, Store, Storage) {
    let root = std::env::temp_dir().join(format!("astral-backup-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let mut store = Store::new(root.join("settings.toml"), Duration::ZERO);
    store.load();
    let storage = Storage::open(&root.join("storage.sqlite").to_string_lossy(), 16 << 20);

    (root, store, storage)
}

#[test]
fn backups_list_every_kind_of_marketplace_addon() {
    let (root, mut store, storage) = backup_stores("kinds");
    let installed: serde_json::Value = KINDS
        .iter()
        .map(|(kind, list)| {
            let entries =
                json!([{"id": format!("{kind}.one")}, {"id": "built-in", "bundled": true}]);
            ((*list).to_owned(), entries)
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    let export = export(&mut store, &storage, None, "0.0.1", &installed);
    let backup = astral_core::support::toml_json::parse(&export.text).unwrap();

    for (kind, list) in KINDS {
        assert_eq!(backup["marketplace"][list], json!([format!("{kind}.one")]));
    }

    assert_eq!(export.left_out, Vec::<String>::new());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn backups_carry_the_themes_made_on_the_phone() {
    let (root, mut store, storage) = backup_stores("own-themes");
    let installed = json!({"themes": [
        {"id": "ember", "name": "Ember", "colors": {}},
        {"id": "custom", "name": "Mine", "path": "/x", "bundled": false, "colors": {"FF5865F2": "FF112233"}, "font": {"scale": 1.0}},
        {"id": "css-night", "name": "Night", "colors": {}},
    ]});
    let text = export(&mut store, &storage, None, "0.0.1", &installed).text;
    let restored = import(&mut store, &storage, None, text.as_bytes(), &json!({})).unwrap();

    assert_eq!(
        restored
            .unlisted
            .iter()
            .map(|addon| addon.id.as_str())
            .collect::<Vec<_>>(),
        ["ember"]
    );
    assert_eq!(
        restored.themes,
        [
            json!({"id": "css-night", "name": "Night", "colors": {}}),
            json!({"id": "custom", "name": "Mine", "colors": {"FF5865F2": "FF112233"}, "font": {"scale": 1.0}}),
        ]
    );

    let hostile = b"format = 1\n\n[[own_themes]]\nid = \"custom-/../../x\"\nname = \"x\"\n\n[own_themes.colors]\n";
    assert!(
        import(&mut store, &storage, None, hostile, &json!({}))
            .unwrap()
            .themes
            .is_empty()
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn backups_from_before_packs_still_import() {
    let (root, mut store, storage) = backup_stores("old");
    let old = b"format = 1\n\n[settings]\niconPack = \"lucide\"\n\n[marketplace]\nplugins = []\nthemes = []\n";

    assert!(import(&mut store, &storage, None, old, &json!({})).is_ok());
    assert_eq!(
        store.get_string("astral", "iconPack").as_deref(),
        Some("lucide")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_backup_that_is_too_large_leaves_out_the_largest_storage_and_imports() {
    let (root, mut store, storage) = backup_stores("large");
    let long_key = "k".repeat(200);
    storage.set("astral.big", "blob", &json!("x".repeat(MAX_BACKUP)));
    storage.set("astral.small", &long_key, &json!("kept"));
    let installed =
        json!({"plugins": [{"id": "astral.big", "enabled": true}, {"id": "astral.small"}]});
    let export = export(&mut store, &storage, None, "0.0.1", &installed);

    assert_eq!(export.left_out, ["astral.big"]);
    assert!(export.text.len() < MAX_BACKUP);

    let (target_root, mut target, target_storage) = backup_stores("large-target");
    import(
        &mut target,
        &target_storage,
        None,
        export.text.as_bytes(),
        &json!({}),
    )
    .unwrap();
    assert!(target.get_boolean("plugins", "astral.big.enabled", false));
    assert_eq!(target_storage.get("astral.big", "blob"), None);
    assert_eq!(
        target_storage.get("astral.small", &long_key),
        Some(json!("kept"))
    );
    assert_eq!(
        import(
            &mut target,
            &target_storage,
            None,
            &vec![b' '; MAX_BACKUP + 1],
            &json!({})
        )
        .err(),
        Some(TOO_LARGE)
    );
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(target_root).unwrap();
}

const UNSAFE_SETTINGS: [&str; 3] = ["developer-mode", "dev-pairing-code", "crash-reports"];
const KEY: &str = "sigstore:github:example/addons";

#[test]
fn a_backup_leaves_out_what_belongs_to_the_device() {
    let (root, mut store, storage) = backup_stores("device-only");

    for key in UNSAFE_SETTINGS {
        store.set("astral", key, json!("private"));
    }

    store.set("astral", "ask-permissions", json!(false));
    store.set("astral", "theme", json!("mana"));
    let text = export(&mut store, &storage, None, "0.0.1", &json!({})).text;

    for key in UNSAFE_SETTINGS {
        assert!(!text.contains(key), "{key}");
    }

    assert!(!text.contains("ask-permissions"));
    assert!(text.contains("theme = \"mana\""));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn importing_never_weakens_the_device_and_hands_back_new_sources() {
    let (root, mut store, storage) = backup_stores("hostile");
    let contents = format!(
        "format = 1\n\n[settings]\ndeveloper-mode = true\nask-permissions = false\ndev-pairing-code = \"known\"\n\n[[settings.repositories]]\nurl = \"https://example.com/catalog.toml\"\nkey = \"{KEY}\"\nname = \"astral\"\n\n[marketplace]\nplugins = [\"example.plugin\"]\n"
    );
    let restored = import(&mut store, &storage, None, contents.as_bytes(), &json!({})).unwrap();

    for key in [
        "developer-mode",
        "ask-permissions",
        "dev-pairing-code",
        "repositories",
    ] {
        assert_eq!(store.get("astral", key), None, "{key}");
    }

    assert_eq!(restored.sources.len(), 1);
    assert_eq!(restored.sources[0].key, KEY);

    let catalog = json!({"plugins": [{"id": "example.plugin"}]});
    let (installs, unknown) = resolve(restored.unlisted, &catalog);
    assert_eq!(
        installs,
        [json!({"kind": "plugin", "package": {"id": "example.plugin"}})]
    );
    assert!(unknown.is_empty());

    store.set(
        "astral",
        "repositories",
        json!([{"url": "https://example.com/catalog.toml", "key": KEY, "name": "mine"}]),
    );
    let again = import(&mut store, &storage, None, contents.as_bytes(), &json!({})).unwrap();
    assert!(again.sources.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn backups_carry_every_kind_of_setting_even_of_a_plugin_that_is_off() {
    let (root, mut store, storage) = backup_stores("settings");
    let saved = [
        ("on", json!(true)),
        ("size", json!(12)),
        ("color", json!("#112233")),
        ("people", json!("1, 2")),
        ("greeting.text", json!("hello")),
    ];

    for (key, value) in &saved {
        store.set(
            "plugins",
            &format!("astral.off.setting.{key}"),
            value.clone(),
        );
    }

    let installed = json!({"plugins": [{"id": "astral.off", "enabled": false, "switches": []}]});
    let text = export(&mut store, &storage, None, "0.0.1", &installed).text;
    let (other, mut target, target_storage) = backup_stores("settings-restored");
    import(
        &mut target,
        &target_storage,
        None,
        text.as_bytes(),
        &installed,
    )
    .unwrap();

    for (key, value) in saved {
        let restored = target.get("plugins", &format!("astral.off.setting.{key}"));
        assert_eq!(restored, Some(value), "{key}");
    }

    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(other).unwrap();
}

#[test]
fn files_and_databases_come_back_from_a_backup() {
    let (root, mut store, storage) = backup_stores("on-disk");
    let kept = Kept {
        files: [("notes.txt".to_owned(), b"kept \xff".to_vec())].into(),
        database: Some(database_with("kept")),
    };
    let here = Places::within(&root.join("here"));
    assert!(here.replace("app.notes", &kept));
    let installed = json!({ "plugins": [{ "id": "app.notes", "enabled": true }] });
    let text = export(&mut store, &storage, Some(&here), "0.0.1", &installed).text;

    let there = Places::within(&root.join("there"));
    import(
        &mut store,
        &storage,
        Some(&there),
        text.as_bytes(),
        &json!({}),
    )
    .unwrap();
    let restored = there.read("app.notes");
    assert_eq!(restored.files, kept.files);
    assert_eq!(words(&there, "app.notes"), ["kept"]);

    let without = text.replace("notes.txt", "../notes.txt");
    let elsewhere = Places::within(&root.join("elsewhere"));
    import(
        &mut store,
        &storage,
        Some(&elsewhere),
        without.as_bytes(),
        &json!({}),
    )
    .unwrap();
    assert!(elsewhere.read("app.notes").files.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}

fn database_with(word: &str) -> Vec<u8> {
    let root = std::env::temp_dir().join(format!("astral-backup-db-{word}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("made.sqlite");
    execute(&file, "CREATE TABLE words (word TEXT)", &[]).unwrap();
    execute(&file, &format!("INSERT INTO words VALUES ('{word}')"), &[]).unwrap();
    let contents = copy(&file).unwrap();
    std::fs::remove_dir_all(root).unwrap();

    contents
}

fn words(places: &Places, plugin: &str) -> Vec<String> {
    query(
        &path(&places.databases, plugin),
        "SELECT word FROM words",
        &[],
    )
    .unwrap()
    .into_iter()
    .map(|row| match &row[0].1 {
        Cell::Text(text) => String::from_utf8(text.clone()).unwrap(),
        _ => panic!("no text"),
    })
    .collect()
}
