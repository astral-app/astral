use std::path::PathBuf;
use std::time::Duration;

use astral_core::settings::store::{
    AstralSettingsHandle, Store, astral_settings_open, flush, save_soon, set_away, store,
};

use serde_json::{Value, json};

fn directory(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("astral-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();

    directory
}

fn read(path: &PathBuf) -> Value {
    toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn write(path: &PathBuf, value: &Value) {
    std::fs::write(path, toml::to_string(value).unwrap()).unwrap();
}

#[test]
fn nested_keys_set_remove_and_prune() {
    let root = directory("nested");
    let file = root.join("settings.toml");
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    assert!(store.set("plugins", "astral.bubbles.enabled", json!(true)));
    assert!(!store.set("plugins", "astral.bubbles.enabled", json!(true)));
    assert!(store.get_boolean("plugins", "astral.bubbles.enabled", false));
    assert!(store.save());
    store.remove("plugins", "astral.bubbles.enabled");
    assert!(store.save());
    assert_eq!(read(&file), json!({}));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn untouched_stores_survive_a_save() {
    let root = directory("lazy");
    let file = root.join("settings.toml");
    write(
        &file,
        &json!({"a":{"x":[1,2,{"y":"z"}]},"b":{"flag":"yes"}}),
    );
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    assert!(store.get_boolean("b", "flag", false));
    assert_eq!(store.get_string("b", "missing"), None);
    store.set("b", "other", json!(2));
    assert!(store.save());
    assert_eq!(
        read(&file),
        json!({"a":{"x":[1,2,{"y":"z"}]},"b":{"flag":"yes","other":2}})
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn corrupt_file_restores_last_good_copy() {
    let root = directory("corrupt");
    let file = root.join("settings.toml");
    write(&file, &json!({"astral":{"theme":"dark"}}));
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    std::fs::write(&file, b"{broken").unwrap();
    let mut reopened = Store::new(file.clone(), Duration::ZERO);
    reopened.load();
    assert_eq!(
        reopened.get_string("astral", "theme").as_deref(),
        Some("dark")
    );
    assert_eq!(read(&file), json!({"astral":{"theme":"dark"}}));
    let backups = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().contains(".corrupt-"))
        .count();
    assert_eq!(backups, 1);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn pending_changes_merge_with_external_edits() {
    let root = directory("merge");
    let file = root.join("settings.toml");
    write(&file, &json!({"a":{"one":1}}));
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    store.set("a", "two", json!(2));
    std::thread::sleep(Duration::from_millis(20));
    write(&file, &json!({"a":{"one":1,"three":3},"b":{"kept":true}}));
    assert!(store.save());
    assert_eq!(
        read(&file),
        json!({"a":{"one":1,"three":3,"two":2},"b":{"kept":true}})
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn staged_changes_clear_and_remove() {
    let root = directory("stage");
    let file = root.join("settings.toml");
    write(&file, &json!({"a":{"one":1,"two":2},"b":{"x":1}}));
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    let changes = json!([{"store":"b","clear":true},{"store":"a","key":"one","remove":true},{"store":"c","key":"d.e","value":"f"}]);
    assert!(store.stage(changes.to_string().as_bytes()));
    assert!(store.save());
    assert_eq!(read(&file), json!({"a":{"two":2},"c":{"d":{"e":"f"}}}));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn nulls_are_left_out_of_the_file() {
    let root = directory("nulls");
    let file = root.join("settings.toml");
    let mut store = Store::new(file.clone(), Duration::ZERO);
    store.load();
    store.set("a", "kept", json!([1, null, 2]));
    store.set("a", "gone", Value::Null);
    assert!(store.save());
    assert_eq!(read(&file), json!({"a":{"kept":[1,2]}}));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_fresh_install_that_saves_nothing_is_not_corrupt_at_the_next_start() {
    let root = directory("fresh");
    let file = root.join("settings.toml");
    Store::new(file.clone(), Duration::ZERO).load();
    Store::new(file.clone(), Duration::ZERO).load();
    let names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["settings.toml"]);
    assert_eq!(read(&file), json!({}));
    std::fs::remove_dir_all(root).unwrap();
}

struct Shared(*const AstralSettingsHandle);

unsafe impl Sync for Shared {}

impl Shared {
    fn open(file: &std::path::Path) -> Shared {
        let path = file.to_string_lossy().into_owned();

        Shared(unsafe { astral_settings_open(path.as_ptr().cast(), path.len(), 0) })
    }

    fn set(&self, key: &str, value: Value) {
        unsafe { store(self.0) }.unwrap().set("a", key, value);
        unsafe { save_soon(self.0) };
    }
}

#[test]
fn settings_changed_together_are_written_once_and_never_lost() {
    let root = directory("together");
    let file = root.join("settings.toml");
    let settings = Shared::open(&file);

    settings.set("launch", json!(1));
    assert_eq!(read(&file), json!({"a":{"launch":1}}));

    set_away(false);
    settings.set("slider", json!(1));
    settings.set("slider", json!(2));
    assert_eq!(read(&file), json!({"a":{"launch":1}}));
    std::thread::sleep(Duration::from_millis(20));
    write(&file, &json!({"a":{"launch":1,"edited":true}}));
    set_away(true);
    assert_eq!(
        read(&file),
        json!({"a":{"launch":1,"edited":true,"slider":2}})
    );

    settings.set("away", json!(true));
    assert_eq!(read(&file)["a"]["away"], true);

    set_away(false);
    settings.set("timer", json!(true));
    let deadline = std::time::Instant::now() + Duration::from_secs(20);

    while read(&file)["a"]["timer"] != true {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }

    std::thread::scope(|scope| {
        for writer in 0..4 {
            let settings = &settings;
            scope.spawn(move || {
                for count in 0..100 {
                    settings.set(&format!("writer{writer}"), json!(count));

                    if count % 25 == writer {
                        assert!(unsafe { store(settings.0) }.unwrap().save());
                    }
                }
            });
        }

        for _ in 0..40 {
            flush();
        }
    });

    set_away(true);
    let saved = read(&file);

    for writer in 0..4 {
        assert_eq!(saved["a"][format!("writer{writer}")], 99);
    }

    assert_eq!(saved["a"]["edited"], true);
    std::fs::remove_dir_all(root).unwrap();
}
