use std::time::Duration;

use astral_core::plugins::backup::{KINDS, MAX_BACKUP, TOO_LARGE, export, import};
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
    let text = export(&mut source, &source_storage, "0.0.1", &installed).text;
    assert!(text.contains("[plugins.\"astral.bubbles\".storage"));
    assert!(!text.contains("enabledPlugin"));
    let mut target = Store::new(root.join("target.toml"), Duration::ZERO);
    target.load();
    let target_storage = Storage::open(&root.join("target.sqlite").to_string_lossy(), 1 << 20);
    let installs = import(&mut target, &target_storage, text.as_bytes(), &json!({})).unwrap();
    assert_eq!(
        target_storage.get("astral.bubbles", "pinned"),
        Some(json!({"ids": ["1", "2"], "count": 2}))
    );
    assert_eq!(installs, json!([]));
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
        import(&mut target, &target_storage, b"format = 2", &json!({})),
        Err("not an astral backup")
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
    let export = export(&mut store, &storage, "0.0.1", &installed);
    let backup = astral_core::support::toml_json::parse(&export.text).unwrap();

    for (kind, list) in KINDS {
        assert_eq!(backup["marketplace"][list], json!([format!("{kind}.one")]));
    }

    assert_eq!(export.left_out, Vec::<String>::new());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn backups_from_before_packs_still_import() {
    let (root, mut store, storage) = backup_stores("old");
    let old = b"format = 1\n\n[settings]\niconPack = \"lucide\"\n\n[marketplace]\nplugins = []\nthemes = []\n";

    assert_eq!(import(&mut store, &storage, old, &json!({})), Ok(json!([])));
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
    let export = export(&mut store, &storage, "0.0.1", &installed);

    assert_eq!(export.left_out, ["astral.big"]);
    assert!(export.text.len() < MAX_BACKUP);

    let (target_root, mut target, target_storage) = backup_stores("large-target");
    import(
        &mut target,
        &target_storage,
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
            &vec![b' '; MAX_BACKUP + 1],
            &json!({})
        ),
        Err(TOO_LARGE)
    );
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(target_root).unwrap();
}
