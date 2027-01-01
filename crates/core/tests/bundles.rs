use core::ffi::{c_char, c_int, c_void};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use astral_core::app::addon_removal::uninstall;
use astral_core::app::bundles;
use astral_core::app::cloud::device::{describe_bundles, describe_installed};

use astral_core::app::cloud::merge::{
    Action, Document, Install, RemovedAddons, drop_unknown_kinds, keep_unexplained, merge,
};

use astral_core::app::state::{self, App, PackKind, Platform, Setup};
use astral_core::app::{theme, theme_schedule};
use astral_core::plugins::backup;
use astral_core::plugins::bundles::{installed, recover};
use astral_core::plugins::signers;

use astral_core::plugins::marketplace::{
    KIND_BUNDLE, KIND_SHADER, KIND_SOUND_PACK, astral_marketplace_configure,
    astral_marketplace_install, valid_package_identifier, when_installed,
};

use astral_core::settings::pages::{action, model};
use astral_core::support::bridge::AstralRustString;
use astral_core::support::crypto::{hex, sha256};
use serde_json::{Value, json};

use crate::support::signing::{public_key, sign_listed};
use crate::support::{changed, configure_pages, on_page, reset_pages, work, write};

const MANIFEST: &str = "id = \"campfire\"\nname = \"Campfire\"\nversion = \"0.0.1\"\n";
const THEME: &str = "id = \"campfire\"\nname = \"Campfire\"\n[colors]\nFF5865F2 = \"FFF97316\"\n";
const WAIT: Duration = Duration::from_secs(10);

fn publish(folder: &Path, files: &[(&str, &str)]) {
    let _ = std::fs::remove_dir_all(folder);
    let mut digests = BTreeMap::new();

    for (relative, text) in files {
        write(&folder.join(relative), text);
        digests.insert((*relative).to_owned(), hex(&sha256(text.as_bytes())));
    }

    sign_listed(folder, &digests);
}

unsafe fn no_network(
    _: *mut c_void,
    _: *const c_char,
    _: usize,
    _: *mut AstralRustString,
) -> c_int {
    0
}

unsafe fn after_install(_: *mut c_void, kind: c_int, identifier: *const c_char, length: usize) {
    let identifier = astral_core::support::bridge::bytes(identifier, length);
    let current = state::app().expect("app");

    if kind == KIND_BUNDLE {
        bundles::updated(current, &String::from_utf8_lossy(identifier));
    } else {
        current.invalidate_packs();
    }
}

struct Phone {
    root: PathBuf,
    app: &'static App,
}

impl Phone {
    fn new(name: &str) -> Phone {
        let root = work(name);
        let state = root.join("state");
        let resources = root.join("resources");
        std::fs::create_dir_all(&state).expect("state");
        std::fs::create_dir_all(&resources).expect("resources");
        let app = state::install(Setup {
            platform: Platform::Ios,
            version: "0.0.1".to_owned(),
            commit: String::new(),
            state: state.to_string_lossy().into_owned(),
            resources: resources.to_string_lossy().into_owned(),
            discord_directory: String::new(),
            discord_version: String::new(),
            languages: Vec::new(),
            recovering: false,
            failed_launches: 0,
            environment: Value::Null,
        });
        let public = public_key();

        unsafe {
            astral_marketplace_configure(
                app.settings_handle(),
                app.state.as_ptr().cast(),
                app.state.len(),
                app.resources.as_ptr().cast(),
                app.resources.len(),
                public.as_ptr().cast(),
                public.len(),
                Some(no_network),
                core::ptr::null_mut(),
                Some(after_install),
                core::ptr::null_mut(),
            );
        }

        Phone { root, app }
    }

    fn state(&self) -> PathBuf {
        self.root.join("state")
    }

    fn served(&self, folder: &str) -> PathBuf {
        self.root.join("served").join(folder)
    }

    fn install(&self, folder: &str, kind: c_int) -> bool {
        self.failure(folder, kind, false).is_none()
    }

    fn failure(&self, folder: &str, kind: c_int, takes_over: bool) -> Option<String> {
        let identifier = folder.rsplit('/').next().expect("id");
        assert!(valid_package_identifier(identifier));
        let package = json!({
            "id": identifier,
            "base": format!("file://{}/", self.served(folder).display()),
            "takes_over": takes_over,
        })
        .to_string();

        unsafe {
            astral_marketplace_install(
                package.as_ptr().cast(),
                package.len(),
                kind,
                None,
                core::ptr::null_mut(),
                None,
            );
        }

        let (sender, receiver) = channel();
        when_installed(
            identifier,
            Box::new(move |failure| {
                let _ = sender.send(failure);
            }),
        );

        receiver.recv_timeout(WAIT).expect("the install ends")
    }

    fn bundle(&self) -> Value {
        bundles::list(self.app)[0].clone()
    }

    fn active(&self) -> [String; 3] {
        [
            theme::active(self.app),
            self.app.active_pack(PackKind::Fonts),
            self.app.active_pack(PackKind::Sounds),
        ]
    }

    fn sounds(&self) -> Vec<(String, bool)> {
        self.app
            .packs(PackKind::Sounds)
            .as_array()
            .expect("sound packs")
            .iter()
            .map(|pack| {
                (
                    pack["id"].as_str().unwrap_or_default().to_owned(),
                    pack.get("bundle").is_some(),
                )
            })
            .collect()
    }
}

const SHADER: &str =
    "fn paint(at: vec2f, size: vec2f, time: f32) -> vec4f { return vec4f(at, 0.0, 1.0); }";

fn campfire(sound: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("manifest.toml", MANIFEST),
        ("theme.toml", THEME),
        ("sound-pack/manifest.toml", MANIFEST),
        ("sound-pack/sounds/mute.m4a", sound),
        ("emoji-pack/manifest.toml", MANIFEST),
        ("emoji-pack/emoji/1f600.png", "a picture"),
        ("shader/manifest.toml", MANIFEST),
        ("shader/shader.wgsl", SHADER),
    ]
}

#[test]
fn a_bundle_installs_applies_updates_and_uninstalls_as_one() {
    let phone = Phone::new("bundles");
    let served = phone.served("bundles/campfire");
    let home = phone.state().join("bundles/campfire");
    publish(&served, &campfire("a bell"));
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));

    assert!(home.join("sound-pack/sounds/mute.m4a").is_file());
    assert!(!home.join("emoji-pack/emoji").exists());
    assert!(!phone.state().join("sound-packs").exists());
    assert_eq!(
        phone.bundle()["parts"],
        json!(["theme", "emoji-pack", "sound-pack", "shader"])
    );
    assert_eq!(phone.bundle()["applied"], json!(false));

    phone.app.select_pack(PackKind::Fonts, "discord");
    assert!(bundles::apply(phone.app, "campfire"));
    assert_eq!(phone.active(), ["campfire", "discord", "campfire"]);
    assert_eq!(phone.bundle()["applied"], json!(true));
    assert_eq!(
        phone.app.emoji_url("1f600"),
        format!("file://{}/emoji-pack/emoji/1f600.png", served.display())
    );
    assert_eq!(
        phone.app.shader().expect("the bundle's shader")["source"],
        json!(SHADER)
    );
    let (sound, _) = phone.app.pack_sound("mute").expect("the bundle's sound");
    assert_eq!(std::fs::read_to_string(&sound).expect("sound"), "a bell");

    theme::apply(phone.app, "discord");
    assert_eq!(phone.bundle()["applied"], json!(false));
    assert_eq!(
        phone.bundle()["used"],
        json!(["emoji-pack", "sound-pack", "shader"])
    );
    let used = bundles::used(phone.app);
    bundles::stop(phone.app, "campfire");
    assert_eq!(phone.active(), ["discord", "discord", "discord"]);
    assert!(bundles::follow(phone.app, &used));
    assert_eq!(phone.active(), ["discord", "discord", "campfire"]);
    assert!(bundles::apply(phone.app, "campfire"));

    publish(&served, &campfire("a louder bell"));
    std::fs::remove_file(served.join("sound-pack/sounds/mute.m4a")).expect("cut off");
    assert!(!phone.install("bundles/campfire", KIND_BUNDLE));
    assert_eq!(std::fs::read_to_string(&sound).expect("sound"), "a bell");
    assert_eq!(phone.bundle()["applied"], json!(true));

    publish(&served, &campfire("a third bell"));
    write(
        &served.join("sound-pack/sounds/mute.m4a"),
        "changed after signing",
    );
    assert!(!phone.install("bundles/campfire", KIND_BUNDLE));
    assert_eq!(phone.bundle()["applied"], json!(true));

    let mut with_code = campfire("a louder bell");
    with_code.push(("main.lua", "return 1"));
    publish(&served, &with_code);
    assert!(!phone.install("bundles/campfire", KIND_BUNDLE));
    assert_eq!(std::fs::read_to_string(&sound).expect("sound"), "a bell");

    publish(
        &served,
        &[
            ("manifest.toml", MANIFEST),
            ("sound-pack/manifest.toml", MANIFEST),
            ("sound-pack/sounds/mute.m4a", "a louder bell"),
        ],
    );
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));
    assert_eq!(phone.active(), ["discord", "discord", "campfire"]);
    assert_eq!(phone.app.active_pack(PackKind::Emoji), "discord");
    assert_eq!(
        std::fs::read_to_string(&sound).expect("sound"),
        "a louder bell"
    );
    assert_eq!(phone.bundle()["applied"], json!(true));

    publish(
        &phone.served("sound-packs/campfire"),
        &[("manifest.toml", MANIFEST), ("sounds/mute.m4a", "its own")],
    );
    assert!(phone.install("sound-packs/campfire", KIND_SOUND_PACK));
    assert_eq!(
        phone.sounds(),
        [
            ("discord".to_owned(), false),
            ("campfire".to_owned(), false)
        ]
    );
    assert_eq!(phone.bundle()["parts"], json!([]));
    assert!(!bundles::apply(phone.app, "campfire"));
    let (own, _) = phone.app.pack_sound("mute").expect("the pack's sound");
    assert_eq!(std::fs::read_to_string(own).expect("sound"), "its own");

    assert!(bundles::uninstall(phone.app, "campfire"));
    assert!(!home.exists());
    assert_eq!(phone.active(), ["discord", "discord", "campfire"]);

    std::fs::remove_dir_all(phone.state().join("sound-packs")).expect("remove the pack");
    phone.app.invalidate_packs();
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));
    assert!(bundles::apply(phone.app, "campfire"));
    assert!(bundles::uninstall(phone.app, "campfire"));
    assert_eq!(phone.active(), ["discord", "discord", "discord"]);
    assert!(!bundles::uninstall(phone.app, "campfire"));
    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn only_whole_bundles_are_listed_and_a_cut_off_replacement_comes_back() {
    let root = work("bundle-folders");
    let state = root.to_string_lossy().into_owned();
    write(
        &root.join("bundles/.campfire.installing/manifest.toml"),
        MANIFEST,
    );
    write(
        &root.join("bundles/.campfire.previous/manifest.toml"),
        MANIFEST,
    );
    write(&root.join("bundles/other/manifest.toml"), MANIFEST);
    assert!(installed(state.as_bytes(), b"").is_empty());

    recover(&root);
    let found = installed(state.as_bytes(), b"");
    assert_eq!(found.len(), 1);
    assert!(root.join("bundles/campfire/manifest.toml").is_file());
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn packs_come_back_from_a_cut_off_replacement_too() {
    let root = work("pack-folders");

    for folder in ["icon-packs", "emoji-packs", "font-packs", "sound-packs"] {
        let home = root.join(folder);
        write(&home.join(".campfire.previous/manifest.toml"), MANIFEST);
        write(&home.join(".campfire.installing/manifest.toml"), MANIFEST);
    }

    recover(&root);

    for folder in ["icon-packs", "emoji-packs", "font-packs", "sound-packs"] {
        let home = root.join(folder);
        assert!(home.join("campfire/manifest.toml").is_file(), "{folder}");
        assert!(!home.join(".campfire.installing").exists(), "{folder}");
    }

    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn settings_show_a_bundle_with_a_switch_and_label_its_parts() {
    let root = work("bundle-pages");
    let handle = crate::support::settings(&root);
    let part = json!({"id": "campfire", "name": "Campfire", "version": "0.0.1", "bundle": "Campfire", "colors": {}});
    on_page("themes", move |_, _| json!([part]));
    on_page("bundles", |_, _| {
        json!([{
            "id": "campfire", "name": "Campfire", "version": "0.0.1", "applied": true,
            "parts": ["theme", "sound-pack"], "used": ["theme", "sound-pack"],
        }])
    });
    let calls = crate::support::recorder::<String>();

    for method in ["stopBundle", "uninstallBundle"] {
        let calls = std::sync::Arc::clone(&calls);
        on_page(method, move |arguments, _| {
            calls
                .lock()
                .expect("calls")
                .push(format!("{method} {}", arguments[0]));
            Value::Null
        });
    }

    configure_pages(handle, "0.0.1");

    assert_eq!(model("design").cards[0].tag, "Part of Campfire");
    action("design", "design.bundles", changed());
    let design = model("design");
    assert!(design.cards[0].on);
    assert_eq!(design.cards[0].version, "v0.0.1 · Theme, Sounds");
    assert_eq!(
        action("design", "more.pack.bundle.campfire", changed()).as_deref(),
        Some("bundle:campfire")
    );
    action("design", "pack.bundle.campfire", changed());

    let page = model("bundle:campfire");
    assert_eq!(page.title, "Campfire");
    assert_eq!(page.sections[1].rows.len(), 2);
    assert_eq!(
        action("bundle:campfire", "uninstall", changed()).as_deref(),
        Some("..")
    );
    assert!(model("bundle:gone").empty.is_some());
    assert_eq!(
        crate::support::recorded(&calls),
        [
            "stopBundle \"campfire\"".to_owned(),
            "uninstallBundle \"campfire\"".to_owned()
        ]
    );
    reset_pages();
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_backup_names_the_bundle_and_not_its_parts() {
    let root = work("bundle-backup");
    let handle = crate::support::settings(&root);
    let storage = astral_core::plugins::storage::Storage::open(
        &root.join("storage.sqlite").to_string_lossy(),
        16 << 20,
    );
    let installed = json!({
        "themes": [{"id": "campfire", "bundle": "Campfire", "colors": {}}],
        "bundles": [{"id": "campfire"}],
    });
    let mut store = unsafe { astral_core::settings::store::store(handle) }.expect("settings");
    let export = backup::export(&mut store, &storage, None, "0.0.1", &installed);
    let read = astral_core::support::toml_json::parse(&export.text).expect("backup");
    assert_eq!(read["marketplace"]["themes"], json!([]));
    assert_eq!(read["marketplace"]["bundles"], json!(["campfire"]));

    let later = export.text.replace("bundles = [", "holograms = [");
    let import =
        backup::import(&mut store, &storage, None, later.as_bytes(), &json!({})).expect("import");
    assert!(import.installs.is_empty() && import.unlisted.is_empty());
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn an_uninstalled_bundle_does_not_come_back_from_a_leftover_folder() {
    let root = work("bundle-leftovers");
    let state = root.to_string_lossy().into_owned();
    let home = root.join("bundles");
    write(&home.join("campfire/manifest.toml"), MANIFEST);
    write(&home.join(".campfire.previous/manifest.toml"), MANIFEST);
    write(&home.join(".campfire.installing/manifest.toml"), MANIFEST);
    recover(&root);
    assert!(!home.join(".campfire.previous").exists());
    assert!(!home.join(".campfire.installing").exists());

    std::fs::remove_dir_all(home.join("campfire")).expect("uninstall");
    recover(&root);
    assert!(installed(state.as_bytes(), b"").is_empty());
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn an_addon_installed_on_its_own_cannot_pass_as_a_part_of_a_bundle() {
    let phone = Phone::new("bundle-claims");
    let claim = "bundle = \"Campfire\"\n";
    write(
        &phone.state().join("themes/campfire.toml"),
        &format!("{claim}{THEME}"),
    );
    write(
        &phone.state().join("sound-packs/campfire/manifest.toml"),
        &format!("{claim}{MANIFEST}"),
    );

    assert!(phone.sounds().contains(&("campfire".to_owned(), false)));
    let themes = theme::list(phone.app);
    assert!(themes[1].get("bundle").is_none());

    theme::apply(phone.app, "campfire");
    bundles::stop(phone.app, "campfire");
    assert_eq!(theme::active(phone.app), "campfire");
    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn an_update_without_the_theme_frees_both_slots_of_the_schedule() {
    let phone = Phone::new("bundle-schedule");
    let served = phone.served("bundles/campfire");
    publish(&served, &campfire("a bell"));
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));
    assert!(bundles::apply(phone.app, "campfire"));
    theme_schedule::set_enabled(phone.app, true);

    publish(
        &served,
        &[
            ("manifest.toml", MANIFEST),
            ("sound-pack/manifest.toml", MANIFEST),
            ("sound-pack/sounds/mute.m4a", "a bell"),
        ],
    );
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));

    for slot in ["theme-day", "theme-night"] {
        assert_eq!(phone.app.text("astral", slot, ""), "discord");
    }

    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn a_restored_theme_waits_for_the_addon_that_has_it() {
    let phone = Phone::new("bundle-restore");
    let served = phone.served("bundles/campfire");
    publish(&served, &campfire("a bell"));

    let backup = "format = 1\n[settings]\ntheme = \"campfire\"\n[marketplace]\nbundles = []\n";
    assert_eq!(theme::apply_backup(phone.app, backup), None);
    assert_eq!(theme::active(phone.app), "discord");

    let backup = backup.replace("[]", "[\"campfire\"]");
    assert_eq!(theme::apply_backup(phone.app, &backup), None);
    assert_eq!(theme::active(phone.app), "campfire");
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));
    assert_eq!(theme::active(phone.app), "campfire");
    assert_eq!(phone.bundle()["used"], json!(["theme"]));
    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn sync_turns_the_schedule_off_before_it_shows_a_bundles_theme() {
    let schedule = |on: bool| {
        json!({"theme-schedule": on})
            .as_object()
            .expect("settings")
            .clone()
    };

    let mut here = synced(None);
    here.kind_mut("themes").applied = Some("paper".to_owned());
    here.settings.insert("astral".to_owned(), schedule(true));
    let mut cloud = synced(Some("theme:campfire"));
    cloud.settings.insert("astral".to_owned(), schedule(false));

    let mut actions = merge(&here, &here, &cloud).actions;
    actions.sort_by_key(Action::order);

    let position =
        |wanted: &dyn Fn(&Action) -> bool| actions.iter().position(wanted).expect("the action");

    let applied = |wanted: &'static str| {
        position(&move |action| matches!(action, Action::Apply { kind, .. } if kind == wanted))
    };

    let off = position(
        &|action| matches!(action, Action::SetSetting { key, .. } if key == "theme-schedule"),
    );
    assert!(off < applied("themes"));
    assert!(applied("themes") < applied("bundles"));
}

fn synced(applied: Option<&str>) -> Document {
    let mut document = Document::empty();
    let kind = document.kind_mut("bundles");
    kind.applied = applied.map(str::to_owned);
    kind.installs = vec![Install {
        id: "campfire".to_owned(),
        url: "https://cdn.example/campfire/".to_owned(),
        enabled: false,
    }];

    document
}

#[test]
fn sync_carries_a_bundle_and_the_parts_in_use() {
    let catalog = json!({"bundles": [{"id": "campfire", "base": "https://cdn.example/campfire/"}]});
    let used = BTreeMap::from([
        ("sound-pack".to_owned(), "campfire".to_owned()),
        ("theme".to_owned(), "unlisted".to_owned()),
    ]);
    let described = describe_bundles(&[json!({"id": "campfire"})], used, &catalog, &[]);
    assert_eq!(described.applied.as_deref(), Some("sound-pack:campfire"));

    let theme = describe_installed("themes", &[], Some("campfire".to_owned()), &catalog, &[]);
    assert_eq!(theme.applied, None);

    let both = "sound-pack:campfire,theme:campfire";
    let merged = merge(&Document::empty(), &Document::empty(), &synced(Some(both)));
    assert_eq!(merged.actions.len(), 2);
    assert_eq!(
        merged.actions[1],
        Action::Apply {
            kind: "bundles".to_owned(),
            id: Some(both.to_owned())
        }
    );
}

#[test]
fn a_cloud_that_never_heard_of_bundles_changes_nothing() {
    let mut remote = Document::empty();
    remote.addons.remove("bundles");
    let mut planned = merge(&remote, &Document::empty(), &remote);
    drop_unknown_kinds(&mut planned.document, &remote);
    assert_eq!(planned.document, remote);
    assert!(planned.actions.is_empty());

    let mut kept = synced(None);
    drop_unknown_kinds(&mut kept, &remote);
    assert_eq!(kept, synced(None));
}

#[test]
fn a_bundle_that_vanished_stays_applied_in_the_cloud() {
    let cloud = synced(Some("theme:campfire"));
    let mut local = Document::empty();
    keep_unexplained(&mut local, &cloud, &cloud, &RemovedAddons::new());
    assert_eq!(local, cloud);

    let removed = RemovedAddons::from([("bundles".to_owned(), "campfire".to_owned())]);
    let mut uninstalled = Document::empty();
    keep_unexplained(&mut uninstalled, &cloud, &cloud, &removed);
    assert_eq!(uninstalled, Document::empty());
}

#[test]
fn an_uninstalled_theme_or_pack_leaves_the_part_a_bundle_brought() {
    let phone = Phone::new("addon-removal");
    publish(&phone.served("bundles/campfire"), &campfire("a bell"));
    publish(
        &phone.served("sound-packs/campfire"),
        &[("manifest.toml", MANIFEST), ("sounds/mute.m4a", "its own")],
    );
    publish(
        &phone.served("sound-packs/lonely"),
        &[
            ("manifest.toml", &MANIFEST.replace("campfire", "lonely")),
            ("sounds/mute.m4a", "alone"),
        ],
    );
    assert!(phone.install("bundles/campfire", KIND_BUNDLE));
    assert!(phone.install("sound-packs/campfire", KIND_SOUND_PACK));
    assert!(phone.install("sound-packs/lonely", KIND_SOUND_PACK));

    phone.app.select_pack(PackKind::Sounds, "campfire");
    assert!(uninstall(phone.app, "sound-packs", "campfire"));
    assert_eq!(phone.app.active_pack(PackKind::Sounds), "campfire");
    assert!(phone.sounds().contains(&("campfire".to_owned(), true)));

    phone.app.select_pack(PackKind::Sounds, "lonely");
    assert!(uninstall(phone.app, "sound-packs", "lonely"));
    assert_eq!(phone.app.active_pack(PackKind::Sounds), "discord");
    assert!(!phone.state().join("sound-packs/lonely").exists());
    assert!(!uninstall(phone.app, "sound-packs", "lonely"));
    assert!(!uninstall(phone.app, "sound-packs", "../themes"));

    write(
        &phone.state().join("themes/paper.toml"),
        &THEME.replace("campfire", "paper"),
    );
    theme::apply(phone.app, "paper");
    assert!(uninstall(phone.app, "themes", "paper"));
    assert_eq!(theme::active(phone.app), "discord");
    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn a_pack_from_another_signer_replaces_an_installed_one_only_after_a_yes() {
    let phone = Phone::new("pack-takeover");
    let folder = "sound-packs/campfire";
    let addon = signers::addon_name("sound-packs", "campfire");
    let sound = phone.state().join(folder).join("sounds/mute.m4a");
    let served = phone.served(folder);
    publish(
        &served,
        &[("manifest.toml", MANIFEST), ("sounds/mute.m4a", "a bell")],
    );
    assert!(phone.install(folder, KIND_SOUND_PACK));
    signers::record(&addon, "another key");

    publish(
        &served,
        &[("manifest.toml", MANIFEST), ("sounds/mute.m4a", "a gong")],
    );
    assert!(
        phone
            .failure(folder, KIND_SOUND_PACK, false)
            .is_some_and(|failure| failure.contains("another signer"))
    );
    assert_eq!(std::fs::read_to_string(&sound).expect("sound"), "a bell");

    assert_eq!(phone.failure(folder, KIND_SOUND_PACK, true), None);
    assert_eq!(std::fs::read_to_string(&sound).expect("sound"), "a gong");
    assert_ne!(signers::signer(&addon).as_deref(), Some("another key"));
    let _ = std::fs::remove_dir_all(&phone.root);
}

#[test]
fn a_shader_installs_on_its_own() {
    let phone = Phone::new("lone-shader");
    let folder = "shaders/campfire";
    publish(
        &phone.served(folder),
        &[("manifest.toml", MANIFEST), ("shader.wgsl", SHADER)],
    );

    assert!(phone.install(folder, KIND_SHADER));

    assert!(phone.state().join(folder).join("shader.wgsl").is_file());
    let shaders = phone.app.packs(PackKind::Shaders);
    assert!(
        shaders
            .as_array()
            .is_some_and(|shaders| shaders.iter().any(|shader| shader["id"] == "campfire"))
    );
    let _ = std::fs::remove_dir_all(&phone.root);
}
