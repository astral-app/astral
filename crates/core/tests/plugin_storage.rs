use astral_core::plugins::storage::{
    OVER_LIMIT, REMOVED, SAVED, Storage, UNAVAILABLE, decode, encode,
};

use serde_json::json;

fn scratch(name: &str) -> String {
    let directory =
        std::env::temp_dir().join(format!("astral-storage-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();

    directory.join("storage.db").to_string_lossy().into_owned()
}

#[test]
fn saves_reads_and_lists_keys_in_order() {
    let storage = Storage::open(&scratch("order"), 512 << 10);
    assert!(storage.available());
    assert_eq!(
        storage.set("shiki", "theme", &json!({"name": "dark"})),
        SAVED
    );
    assert_eq!(storage.set("shiki", "alpha", &json!(1)), SAVED);
    assert_eq!(
        storage.set("shiki", "theme", &json!({"name": "light"})),
        SAVED
    );
    assert_eq!(
        storage.get("shiki", "theme"),
        Some(json!({"name": "light"}))
    );
    assert_eq!(storage.keys("shiki"), vec!["alpha", "theme"]);
    assert_eq!(storage.get("other", "theme"), None);
}

#[test]
fn null_removes_and_remove_all_clears_one_plugin() {
    let storage = Storage::open(&scratch("remove"), 512 << 10);
    storage.set("a", "one", &json!(true));
    storage.set("b", "one", &json!(true));
    assert_eq!(storage.set("a", "one", &serde_json::Value::Null), REMOVED);
    assert_eq!(storage.get("a", "one"), None);
    storage.set("a", "two", &json!(2));
    assert!(storage.remove_all("a"));
    assert!(storage.keys("a").is_empty());
    assert_eq!(storage.keys("b"), vec!["one"]);
}

#[test]
fn enforces_the_per_plugin_limit_excluding_the_replaced_key() {
    let storage = Storage::open(&scratch("limit"), 32);
    assert_eq!(
        storage.set("p", "k", &json!("0123456789012345678901")),
        SAVED
    );
    assert_eq!(
        storage.set("p", "k", &json!("abcdefghijabcdefghijab")),
        SAVED
    );
    assert_eq!(storage.set("p", "x", &json!("0123456789")), OVER_LIMIT);
    assert_eq!(storage.set("q", "x", &json!("0123456789")), SAVED);
}

#[test]
fn reports_unavailable_when_the_path_cannot_open() {
    let storage = Storage::open("/nonexistent-astral/dir/storage.db", 1024);
    assert!(!storage.available());
    assert_eq!(storage.set("p", "k", &json!(1)), UNAVAILABLE);
    assert_eq!(storage.get("p", "k"), None);
}

#[test]
fn a_write_ahead_database_does_not_wait_for_the_storage_on_every_save() {
    use astral_core::support::sqlite_api::{Database, OPEN_CREATE, OPEN_READWRITE, ROW};

    const NORMAL: i64 = 1;
    let database = Database::open(&scratch("durability"), OPEN_READWRITE | OPEN_CREATE).unwrap();
    database.write_ahead();
    let mut statement = database.prepare("PRAGMA synchronous", &[]);

    assert_eq!(statement.step(), ROW);
    assert_eq!(statement.integer(0), NORMAL);
}

#[test]
fn plugin_files_stay_inside_their_quota() {
    use astral_core::plugins::files::{
        QUOTA, Written, list, read, remove, remove_all, used, valid_name, write,
    };

    let root = std::path::PathBuf::from(scratch("files")).with_file_name("plugin-files");
    assert!(matches!(
        write(&root, "a", "notes.txt", b"hello"),
        Written::Saved
    ));
    assert!(matches!(
        write(&root, "a", "notes.txt", b"hi"),
        Written::Saved
    ));
    assert_eq!(read(&root, "a", "notes.txt").as_deref(), Some(&b"hi"[..]));
    assert_eq!(used(&root, "a"), 2);
    let big = vec![0u8; usize::try_from(QUOTA).unwrap()];
    assert!(matches!(
        write(&root, "a", "big.bin", &big),
        Written::OverQuota
    ));
    assert_eq!(list(&root, "a"), vec![("notes.txt".to_owned(), 2)]);
    assert!(
        !valid_name(".hidden")
            && !valid_name("../escape")
            && !valid_name("a/b")
            && valid_name("cache-1.json")
    );
    assert!(remove(&root, "a", "notes.txt"));
    assert_eq!(used(&root, "a"), 0);
    assert!(matches!(write(&root, "a", "again", b"x"), Written::Saved));
    remove_all(&root, "a");
    assert!(list(&root, "a").is_empty());
}

#[test]
fn large_values_are_stored_compressed_and_read_back() {
    let storage = Storage::open(&scratch("compressed"), 64 << 10);
    let history: Vec<String> = (0..2000).map(|index| format!("entry {index}")).collect();
    let value = json!({ "history": history });
    let text = value.to_string();
    assert!(text.len() > 20 << 10);
    assert_eq!(storage.set("logger", "history", &value), SAVED);
    assert_eq!(storage.get("logger", "history"), Some(value));
    assert!(storage.used("logger") < text.len() / 4);
}

#[test]
fn small_values_and_old_rows_stay_plain_json() {
    let small = json!({"name": "dark"}).to_string();
    assert_eq!(encode(&small), small.as_bytes());
    assert_eq!(decode(small.as_bytes()), Some(json!({"name": "dark"})));
    let large = "x".repeat(10_000);
    let quoted = json!(large).to_string();
    assert_eq!(decode(&encode(&quoted)), Some(json!(large)));
    assert!(encode(&quoted).len() < quoted.len());
}

#[test]
fn copying_keeps_values_the_new_plugin_already_has() {
    let storage = Storage::open(&scratch("copy"), 512 << 10);
    storage.set("astral.old", "theme", &json!("dark"));
    storage.set("astral.old", "count", &json!(3));
    storage.set("astral.new", "count", &json!(9));
    assert!(storage.copy("astral.old", "astral.new"));
    assert_eq!(storage.get("astral.new", "theme"), Some(json!("dark")));
    assert_eq!(storage.get("astral.new", "count"), Some(json!(9)));
    assert_eq!(storage.get("astral.old", "theme"), Some(json!("dark")));
}

#[test]
fn the_kept_total_matches_what_is_stored() {
    let path = scratch("total");
    let storage = Storage::open(&path, 512 << 10);
    let added_up_again = |plugin: &str| Storage::open(&path, 512 << 10).used(plugin);
    let large = json!("é".repeat(5000));

    storage.set("a", "ключ", &large);
    storage.set("a", "plain", &json!("one"));
    storage.set("a", "plain", &json!("longer than before"));
    assert_eq!(storage.used("a"), added_up_again("a"));
    storage.remove("a", "ключ");
    storage.remove("a", "missing");
    assert_eq!(
        storage.used("a"),
        "plain".len() + r#""longer than before""#.len()
    );
    assert_eq!(storage.used("a"), added_up_again("a"));
    assert_eq!(storage.used("b"), 0);
    storage.set("b", "own", &json!(1));
    storage.copy("a", "b");
    assert_eq!(storage.used("b"), added_up_again("b"));
    assert!(storage.used("b") > storage.used("a"));
    storage.remove_all("a");
    assert_eq!(storage.used("a"), 0);
    assert_eq!(added_up_again("a"), 0);
}

#[test]
fn a_declared_limit_below_the_global_one_is_enforced() {
    let storage = Storage::open(&scratch("declared"), 512 << 10);
    let value = json!("x".repeat(3000));

    assert_eq!(
        storage.set_within("small", "a", &value, 1 << 10),
        OVER_LIMIT
    );
    assert_eq!(storage.set_within("small", "a", &value, 4 << 10), SAVED);
    assert_eq!(
        storage.set_within("small", "b", &value, 4 << 10),
        OVER_LIMIT
    );
}

#[test]
fn a_declared_limit_never_raises_the_global_one() {
    let storage = Storage::open(&scratch("raise"), 1 << 10);
    let value = json!("x".repeat(2000));

    assert_eq!(storage.set_within("big", "a", &value, 64 << 10), OVER_LIMIT);
}

#[test]
fn the_manifest_declares_storage_in_kilobytes() {
    use astral_core::lua::plugins::package::storage_limit_of;

    let declared: toml::Table = toml::from_str("storage_kb = 64").unwrap();
    let zero: toml::Table = toml::from_str("storage_kb = 0").unwrap();
    let missing: toml::Table = toml::from_str("name = \"x\"").unwrap();

    assert_eq!(storage_limit_of(&declared), Some(64 << 10));
    assert_eq!(storage_limit_of(&zero), None);
    assert_eq!(storage_limit_of(&missing), None);
}
