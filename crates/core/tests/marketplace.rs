use core::ffi::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use astral_core::plugins::marketplace::{
    DiscordBuild, InstallStatus, astral_marketplace_catalog, astral_marketplace_configure,
    astral_marketplace_install, astral_marketplace_refresh, astral_marketplace_state,
    catalog_sequence, counts_due, install_status, stop_install, stop_list_reason, stop_reason,
    when_installed,
};

use astral_core::plugins::signers;

use astral_core::settings::store::{astral_settings_open, astral_settings_set};
use astral_core::support::bridge::AstralRustString;
use astral_core::support::{chunking, one_file};

use crate::support::signing;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn take(string: AstralRustString) -> Option<String> {
    if string.bytes.is_null() {
        return None;
    }

    let text = String::from_utf8_lossy(unsafe {
        core::slice::from_raw_parts(string.bytes, string.length)
    })
    .into_owned();
    unsafe { astral_core::support::bridge::astral_rust_string_free(string) };

    Some(text)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();

    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());

        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

unsafe fn no_network(
    _: *mut c_void,
    _: *const c_char,
    _: usize,
    _: *mut AstralRustString,
) -> c_int {
    0
}

unsafe fn installed(context: *mut c_void, kind: c_int, identifier: *const c_char, length: usize) {
    let sender = unsafe { &*(context as *const Sender<(c_int, String)>) };
    let identifier = String::from_utf8_lossy(unsafe {
        core::slice::from_raw_parts(identifier.cast::<u8>(), length)
    })
    .into_owned();
    let _ = sender.send((kind, identifier));
}

unsafe fn changed(_: *mut c_void) {}

unsafe fn stops_the_plugin(_: *mut c_void) {
    stop_install("astral.fix-gif-download");
}

unsafe fn print_log(
    _: *mut c_void,
    _: c_int,
    _: *const c_char,
    _: usize,
    message: *const c_char,
    length: usize,
) {
    eprintln!(
        "log: {}",
        String::from_utf8_lossy(unsafe {
            core::slice::from_raw_parts(message.cast::<u8>(), length)
        })
    );
}

fn wait_for(condition: impl Fn() -> bool) {
    for _ in 0..200 {
        if condition() {
            return;
        }

        std::thread::sleep(Duration::from_millis(25));
    }

    panic!("timed out");
}

fn end_of(identifier: &str) -> Option<String> {
    let (sender, receiver) = channel();
    when_installed(
        identifier,
        Box::new(move |failure| {
            let _ = sender.send(failure);
        }),
    );

    receiver.recv_timeout(Duration::from_secs(10)).unwrap()
}

fn signed_names(signature: &[u8]) -> Vec<String> {
    let text = std::str::from_utf8(signature).unwrap();
    let signed = astral_core::support::toml_json::parse(text).unwrap();

    signed["files"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

#[test]
fn installs_signed_plugins_themes_and_packs_from_a_file_catalog() {
    unsafe {
        astral_core::support::log::astral_set_log_sink(Some(print_log), core::ptr::null_mut(), None)
    };

    let root = std::env::temp_dir().join(format!("astral-marketplace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let catalog = root.join("catalog");
    let state = root.join("state");
    std::fs::create_dir_all(&state).unwrap();
    copy_tree(&repository().join("packages/catalog"), &catalog);
    copy_tree(
        &repository().join("packages/addons/themes"),
        &catalog.join("themes"),
    );
    copy_tree(
        &repository().join("packages/addons/plugins/fix-gif-download"),
        &catalog.join("plugins/astral.fix-gif-download"),
    );
    signing::sign_addon(&catalog.join("plugins/astral.fix-gif-download"));
    let dictionary = std::fs::read(repository().join("packages/catalog/addons.zdict")).unwrap();
    let served_manifest = catalog.join("plugins/astral.fix-gif-download/manifest.toml");
    let original_manifest = std::fs::read(&served_manifest).unwrap();
    let compressed = zstd::bulk::Compressor::with_dictionary(19, &dictionary)
        .unwrap()
        .compress(&original_manifest)
        .unwrap();
    std::fs::write(served_manifest.with_extension("toml.zst"), compressed).unwrap();
    std::fs::write(&served_manifest, b"only the compressed copy is valid").unwrap();
    std::fs::create_dir_all(catalog.join("emoji-packs/fluent")).unwrap();

    for name in ["manifest.toml", "signature"] {
        std::fs::copy(
            repository()
                .join("packages/addons/emoji-packs/fluent")
                .join(name),
            catalog.join("emoji-packs/fluent").join(name),
        )
        .unwrap();
    }

    signing::sign_partial_pack(&catalog.join("emoji-packs/fluent"));
    let index = std::fs::read(catalog.join("index.toml")).unwrap();
    std::fs::write(catalog.join("index.toml.sig"), signing::sign(&index)).unwrap();

    let settings_path = state.join("settings.toml").to_string_lossy().into_owned();

    let settings =
        unsafe { astral_settings_open(settings_path.as_ptr().cast(), settings_path.len(), 0) };

    let url = serde_json::Value::String(format!("file://{}", catalog.join("index.toml").display()))
        .to_string();

    unsafe {
        astral_settings_set(
            settings,
            "astral".as_ptr().cast(),
            6,
            "catalog".as_ptr().cast(),
            7,
            url.as_ptr().cast(),
            url.len(),
        )
    };

    let key = signing::public_key();
    let (sender, receiver) = channel::<(c_int, String)>();
    let sender = Box::leak(Box::new(sender));
    let state_text = state.to_string_lossy().into_owned();
    let resources = repository().join("packages").to_string_lossy().into_owned();

    unsafe {
        astral_marketplace_configure(
            settings,
            state_text.as_ptr().cast(),
            state_text.len(),
            resources.as_ptr().cast(),
            resources.len(),
            key.as_ptr().cast(),
            key.len(),
            Some(no_network),
            core::ptr::null_mut(),
            Some(installed),
            (sender as *mut Sender<(c_int, String)>).cast(),
        );
        astral_marketplace_refresh(Some(changed), core::ptr::null_mut(), None);
    }

    wait_for(|| take(astral_marketplace_state()).as_deref() == Some("ready"));
    let listed: serde_json::Value =
        serde_json::from_str(&take(astral_marketplace_catalog()).unwrap()).unwrap();
    let plugin = listed["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "astral.fix-gif-download")
        .unwrap()
        .to_string();
    let theme = listed["themes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "mana")
        .unwrap()
        .to_string();
    let pack = listed["emoji-packs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == "fluent")
        .unwrap()
        .to_string();

    unsafe {
        astral_marketplace_install(
            pack.as_ptr().cast(),
            pack.len(),
            3,
            Some(changed),
            core::ptr::null_mut(),
            None,
        );
        astral_marketplace_install(
            theme.as_ptr().cast(),
            theme.len(),
            1,
            Some(changed),
            core::ptr::null_mut(),
            None,
        );
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        );
    }

    let mut done: Vec<_> = (0..3)
        .map(|_| receiver.recv_timeout(Duration::from_secs(10)).unwrap())
        .collect();
    done.sort();
    assert_eq!(
        done,
        vec![
            (0, "astral.fix-gif-download".to_owned()),
            (1, "mana".to_owned()),
            (3, "fluent".to_owned())
        ]
    );
    assert!(state.join("emoji-packs/fluent/manifest.toml").is_file());
    assert!(!state.join("emoji-packs/fluent/emoji").exists());
    assert_eq!(
        std::fs::read_to_string(state.join("emoji-packs/fluent/origin")).unwrap(),
        format!("file://{}/", catalog.join("emoji-packs/fluent").display())
    );
    std::fs::write(
        state.join("emoji-packs/fluent/origin"),
        "https://media.githubusercontent.com/media/astral-app/astral/deleted-branch/packages/addons/emoji-packs/fluent/",
    )
    .unwrap();
    unsafe { astral_marketplace_refresh(Some(changed), core::ptr::null_mut(), None) };
    wait_for(|| take(astral_marketplace_state()).as_deref() == Some("ready"));
    assert_eq!(
        std::fs::read_to_string(state.join("emoji-packs/fluent/origin")).unwrap(),
        format!("file://{}/", catalog.join("emoji-packs/fluent").display())
    );
    assert!(state.join("themes/mana.toml").is_file());
    assert!(
        state
            .join("plugins/astral.fix-gif-download/main.lua")
            .is_file()
    );
    assert_eq!(
        std::fs::read(state.join("plugins/astral.fix-gif-download/manifest.toml")).unwrap(),
        original_manifest
    );
    assert!(
        !state
            .join("plugins/.astral.fix-gif-download.installing")
            .exists()
    );
    wait_for(|| {
        ["mana", "fluent", "astral.fix-gif-download"]
            .iter()
            .all(|identifier| install_status(identifier).is_none())
    });
    let plugin_folder = state.join("plugins/astral.fix-gif-download");
    std::fs::remove_dir_all(&plugin_folder).unwrap();

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(stops_the_plugin),
            core::ptr::null_mut(),
            None,
        )
    };
    end_of("astral.fix-gif-download");
    assert_eq!(install_status("astral.fix-gif-download"), None);
    assert!(!plugin_folder.exists());
    assert!(
        !state
            .join("plugins/.astral.fix-gif-download.installing")
            .exists()
    );

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };
    receiver.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(end_of("astral.fix-gif-download"), None);
    let served_main = catalog.join("plugins/astral.fix-gif-download/main.lua");
    let installed_main = state.join("plugins/astral.fix-gif-download/main.lua");
    let original_main = std::fs::read(&installed_main).unwrap();
    std::fs::remove_file(&served_main).unwrap();

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };

    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        (0, "astral.fix-gif-download".to_owned())
    );
    assert_eq!(end_of("astral.fix-gif-download"), None);
    assert_eq!(std::fs::read(&installed_main).unwrap(), original_main);
    let served_plugin = catalog.join("plugins/astral.fix-gif-download");
    let served_index = served_plugin.join(format!("main.lua{}", chunking::INDEX_EXTENSION));
    let chunk_folder = served_plugin.join(chunking::CHUNK_FOLDER);
    std::fs::create_dir_all(&chunk_folder).unwrap();
    std::fs::write(&served_index, chunking::index(&original_main)).unwrap();

    for chunk in chunking::chunks(&original_main) {
        std::fs::write(
            chunk_folder.join(&chunk.digest),
            &original_main[chunk.range],
        )
        .unwrap();
    }

    std::fs::write(
        &installed_main,
        [b"-- edited\n".as_slice(), &original_main].concat(),
    )
    .unwrap();

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };

    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        (0, "astral.fix-gif-download".to_owned())
    );
    assert_eq!(end_of("astral.fix-gif-download"), None);
    assert_eq!(std::fs::read(&installed_main).unwrap(), original_main);

    signers::record("astral.fix-gif-download", "another key");
    let edited = [b"-- theirs\n".as_slice(), &original_main].concat();
    std::fs::write(&installed_main, &edited).unwrap();

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };

    assert_eq!(
        end_of("astral.fix-gif-download").as_deref(),
        Some("the installed addon comes from another signer")
    );
    assert!(matches!(
        install_status("astral.fix-gif-download"),
        Some(InstallStatus::Failed { .. })
    ));
    assert_eq!(std::fs::read(&installed_main).unwrap(), edited);

    let mut approved: serde_json::Value = serde_json::from_str(&plugin).unwrap();
    approved["takes_over"] = serde_json::Value::Bool(true);
    let approved = approved.to_string();

    unsafe {
        astral_marketplace_install(
            approved.as_ptr().cast(),
            approved.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };

    assert_eq!(
        receiver.recv_timeout(Duration::from_secs(10)).unwrap(),
        (0, "astral.fix-gif-download".to_owned())
    );
    assert_eq!(end_of("astral.fix-gif-download"), None);
    assert_eq!(std::fs::read(&installed_main).unwrap(), original_main);
    assert_eq!(signers::signer("astral.fix-gif-download"), Some(key));
    std::fs::remove_file(&served_index).unwrap();
    std::fs::remove_dir_all(&chunk_folder).unwrap();
    std::fs::write(&served_main, "return 1").unwrap();
    std::fs::write(&installed_main, "return 2").unwrap();

    unsafe {
        astral_marketplace_install(
            plugin.as_ptr().cast(),
            plugin.len(),
            0,
            Some(changed),
            core::ptr::null_mut(),
            None,
        )
    };

    assert!(end_of("astral.fix-gif-download").is_some());
    assert!(
        state
            .join("plugins/astral.fix-gif-download/main.lua")
            .is_file()
    );
    assert!(stop_list_reason(DiscordBuild::PhoenixImage("not-listed")).is_none());

    let installed_plugin = state.join("plugins/astral.fix-gif-download");
    let signature = std::fs::read(served_plugin.join("signature")).unwrap();
    let names = signed_names(&signature);
    std::fs::write(&served_main, &original_main).unwrap();
    std::fs::write(&served_manifest, &original_manifest).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = names
        .into_iter()
        .map(|name| {
            let contents = std::fs::read(served_plugin.join(&name)).unwrap();
            (name, contents)
        })
        .collect();
    files.push(("signature".to_owned(), signature));
    let packed = one_file::pack(
        files
            .iter()
            .map(|(name, contents)| (name.as_str(), contents.as_slice())),
    )
    .unwrap();
    std::fs::remove_dir_all(&served_plugin).unwrap();
    std::fs::create_dir_all(&served_plugin).unwrap();

    for (served, expected) in [(&packed[..], true), (&packed[..packed.len() / 2], false)] {
        std::fs::write(served_plugin.join(one_file::NAME), served).unwrap();
        std::fs::remove_dir_all(&installed_plugin).unwrap_or_default();
        std::fs::remove_dir_all(state.join("store")).unwrap_or_default();

        unsafe {
            astral_marketplace_install(
                plugin.as_ptr().cast(),
                plugin.len(),
                0,
                Some(changed),
                core::ptr::null_mut(),
                None,
            )
        };

        assert_eq!(end_of("astral.fix-gif-download").is_none(), expected);
        assert_eq!(installed_plugin.join("main.lua").is_file(), expected);
    }

    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_newest_stop_list_decides() {
    use serde_json::{Value, json};

    let catalog = |sequence: u64, passive: Value| json!({ "astral": { "sequence": sequence }, "compatibility": { "passive": passive } });
    let image = DiscordBuild::PhoenixImage("AAAA-1111");
    let listed = json!([
        { "phoenix": "aaaa-1111", "reason": "blank chats" },
        { "android": 361_042, "reason": "crash loop" },
        "bbbb-2222",
    ]);

    let reason = |saved: &Value, bundled: &Value, build| {
        stop_reason([bundled.clone(), saved.clone()], build)
    };

    let older = catalog(5, json!([]));
    let newer = catalog(6, listed.clone());
    assert_eq!(
        reason(&older, &newer, image).as_deref(),
        Some("blank chats")
    );
    assert_eq!(
        reason(&newer, &older, image).as_deref(),
        Some("blank chats")
    );

    let lifted = catalog(7, json!([]));
    assert_eq!(reason(&newer, &lifted, image), None);
    assert_eq!(reason(&lifted, &newer, image), None);

    let named = |build| stop_reason([newer.clone()], build);
    assert_eq!(
        named(DiscordBuild::AndroidVersionCode(361_042)).as_deref(),
        Some("crash loop")
    );
    assert_eq!(named(DiscordBuild::AndroidVersionCode(361_043)), None);
    assert!(named(DiscordBuild::PhoenixImage("BBBB-2222")).is_some());
    assert_eq!(named(DiscordBuild::PhoenixImage("361042")), None);
    assert_eq!(named(DiscordBuild::PhoenixImage("")), None);
    assert_eq!(stop_reason([], image), None);
}

#[test]
fn catalog_entries_name_the_apis_they_use_and_provide() {
    use astral_core::plugins::marketplace::{api_uses, provides_api};
    use serde_json::json;

    let provider = json!({ "id": "astral.formatter", "provides": { "api": "format@1.2" } });
    let consumer = json!({ "id": "astral.consumer", "uses": { "api": ["format@1.1", "other@2"] } });
    assert!(provides_api(&provider, "format@1.1"));
    assert!(!provides_api(&provider, "format@2"));
    assert_eq!(api_uses(&consumer), vec!["format@1.1", "other@2"]);
    assert!(api_uses(&provider).is_empty());
}

#[test]
fn catalogs_are_ordered_by_their_signed_sequence() {
    assert_eq!(
        catalog_sequence(&serde_json::json!({"astral": {"sequence": 7}})),
        7
    );
    assert_eq!(catalog_sequence(&serde_json::json!({"astral": {}})), 0);
}

#[test]
fn counts_are_asked_for_at_most_once_per_half_hour() {
    let asked = 1_000_000;

    assert!(counts_due(asked, 0));
    assert!(!counts_due(asked + 1_799, asked));
    assert!(counts_due(asked + 1_800, asked));
    assert!(counts_due(asked - 1, asked));
}
