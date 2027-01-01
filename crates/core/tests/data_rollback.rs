use std::path::PathBuf;
use std::time::Duration;

use astral_core::lua::plugins::database::{execute, path, query};
use astral_core::plugins::data_rollback::{
    before_start, has_newer, keep, on_older_data, read, use_newer,
};

use astral_core::plugins::on_disk::Places;
use astral_core::plugins::rollback::{replace_keeping_previous, roll_back, settle};
use astral_core::plugins::storage::Storage;
use astral_core::settings::store::Store;
use serde_json::{Value, json};

const ADDON: &str = "app.example";
const SETTING: &str = "app.example.setting.color";
const TOO_MUCH: usize = 2 << 20;

struct Phone {
    root: PathBuf,
    store: Store,
    storage: Storage,
}

impl Phone {
    fn new(name: &str) -> Phone {
        let state = std::env::temp_dir().join(format!(
            "astral-data-rollback-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&state);
        let root = state.join("plugins");
        std::fs::create_dir_all(&root).unwrap();
        let mut store = Store::new(state.join("settings.toml"), Duration::ZERO);
        store.load();
        let storage = Storage::open(&state.join("storage.sqlite").to_string_lossy(), 4 << 20);

        Phone {
            root,
            store,
            storage,
        }
    }

    fn save(&mut self, items: &Value, color: &str) {
        self.storage.set(ADDON, "items", items);
        self.store.set("plugins", SETTING, json!(color));
        self.store.save();
    }

    fn saved(&mut self) -> (Option<Value>, Option<Value>) {
        (
            self.storage.get(ADDON, "items"),
            self.store.get("plugins", SETTING),
        )
    }

    fn update(&mut self, version: &str) {
        let staging = self.root.join(".staging");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(
            staging.join("manifest.toml"),
            format!("id = \"{ADDON}\"\nversion = \"{version}\"\n"),
        )
        .unwrap();
        replace_keeping_previous(&self.root, ADDON, &staging).unwrap();
    }

    fn keep(&mut self, finished: bool) {
        let data = read(&mut self.store, &self.storage, ADDON).unwrap();
        keep(&self.root, ADDON, data, finished);
    }

    fn launch(&mut self) -> Vec<String> {
        before_start(&self.root, &mut self.store, &self.storage)
    }

    fn hidden_files(&self) -> Vec<String> {
        std::fs::read_dir(&self.root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect()
    }
}

fn updated(name: &str) -> Phone {
    let mut phone = Phone::new(name);
    phone.update("1");
    settle(&phone.root);
    phone.save(&json!(["a", "b"]), "red");
    phone.storage.set(ADDON, "only-old", &json!(1));
    phone.update("2");
    phone.keep(true);
    phone.save(&json!({ "a": true, "b": true }), "blue");
    phone.storage.remove(ADDON, "only-old");

    phone
}

#[test]
fn a_crashing_update_gives_the_old_data_back_and_keeps_the_newer() {
    let mut phone = updated("restore");
    assert_eq!(roll_back(&phone.root), [ADDON]);
    assert_eq!(phone.launch(), [ADDON]);
    assert_eq!(phone.saved(), (Some(json!(["a", "b"])), Some(json!("red"))));
    assert_eq!(phone.storage.get(ADDON, "only-old"), Some(json!(1)));
    assert_eq!(on_older_data(&phone.root), [ADDON]);

    settle(&phone.root);
    assert!(phone.launch().is_empty());
    assert!(has_newer(&phone.root, ADDON), "a healthy launch keeps it");

    assert!(use_newer(
        &phone.root,
        ADDON,
        &mut phone.store,
        &phone.storage
    ));
    assert_eq!(
        phone.saved(),
        (Some(json!({ "a": true, "b": true })), Some(json!("blue")))
    );
    assert_eq!(phone.storage.get(ADDON, "only-old"), None);
    assert!(on_older_data(&phone.root).is_empty());
}

#[test]
fn old_data_that_cannot_be_put_back_is_tried_again_at_the_next_start() {
    let mut phone = updated("retry");
    roll_back(&phone.root);
    let working = std::mem::replace(&mut phone.storage, Storage::open("/", 4 << 20));
    assert!(phone.launch().is_empty());

    phone.storage = working;
    assert_eq!(phone.launch(), [ADDON]);
    assert_eq!(phone.saved(), (Some(json!(["a", "b"])), Some(json!("red"))));
    assert_eq!(on_older_data(&phone.root), [ADDON]);
}

#[test]
fn a_healthy_update_leaves_no_copies() {
    let mut phone = updated("healthy");
    assert!(phone.launch().is_empty());
    settle(&phone.root);
    assert!(roll_back(&phone.root).is_empty());
    assert_eq!(phone.hidden_files(), Vec::<String>::new());
    assert_eq!(phone.saved().1, Some(json!("blue")));
}

#[test]
fn what_the_old_version_saved_last_is_in_the_copy() {
    let mut phone = Phone::new("last");
    phone.update("1");
    settle(&phone.root);
    phone.save(&json!(["a"]), "red");
    phone.update("2");
    phone.keep(false);
    phone.save(&json!(["a", "last"]), "red");
    assert!(phone.launch().is_empty());
    phone.save(&json!("from the new version"), "red");
    assert!(phone.launch().is_empty());
    roll_back(&phone.root);
    assert_eq!(phone.launch(), [ADDON]);
    assert_eq!(phone.saved().0, Some(json!(["a", "last"])));
}

#[test]
fn an_addon_that_saved_too_much_keeps_its_newer_data() {
    let mut phone = Phone::new("large");
    phone.update("1");
    settle(&phone.root);
    let mut state = 1_u64;
    let noise: String = (0..TOO_MUCH)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            char::from(b'0' + u8::try_from(state >> 58).unwrap())
        })
        .collect();
    phone.save(&json!(noise), "red");
    phone.update("2");
    phone.keep(true);
    phone.save(&json!("new"), "blue");
    assert_eq!(roll_back(&phone.root), [ADDON]);
    assert!(phone.launch().is_empty());
    assert_eq!(phone.saved().0, Some(json!("new")));
}

#[test]
fn files_and_the_database_go_back_with_the_rest() {
    let mut phone = Phone::new("on-disk");
    phone.update("1");
    settle(&phone.root);
    let places = Places::within(phone.root.parent().unwrap());
    let database = path(&places.databases, ADDON);
    let file = places.files.join(ADDON).join("notes.txt");
    let run = |sql: &str| execute(&database, sql, &[]);
    let has = |column: &str| {
        query(&database, &format!("SELECT {column} FROM notes"), &[])
            .is_ok_and(|rows| rows.len() == 1)
    };
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "old").unwrap();
    run("CREATE TABLE notes (body TEXT)").unwrap();
    run("INSERT INTO notes VALUES ('one')").unwrap();

    phone.update("2");
    phone.keep(true);
    std::fs::write(&file, "new").unwrap();
    run("ALTER TABLE notes RENAME COLUMN body TO text").unwrap();
    assert!(has("text"));

    roll_back(&phone.root);
    assert_eq!(phone.launch(), [ADDON]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "old");
    assert!(has("body"));

    assert!(use_newer(
        &phone.root,
        ADDON,
        &mut phone.store,
        &phone.storage
    ));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new");
    assert!(has("text"));
    assert!(on_older_data(&phone.root).is_empty());
    assert!(
        phone
            .hidden_files()
            .iter()
            .all(|name| !name.ends_with(".files"))
    );
}
