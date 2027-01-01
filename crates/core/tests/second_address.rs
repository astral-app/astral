use core::ffi::{c_char, c_int, c_void};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use astral_core::plugins::marketplace::{
    astral_marketplace_catalog, astral_marketplace_configure, astral_marketplace_install,
    astral_marketplace_refresh, astral_marketplace_state, reachable_address, when_installed,
};
use astral_core::settings::store::astral_settings_open;
use astral_core::support::bridge::{AstralRustString, optional};
use astral_core::support::crypto::{hex, sha256};
use serde_json::Value;

use crate::support::signing;

const FIRST: &str = "https://astral.llc/catalog/";
const SECOND: &str = "https://raw.githubusercontent.com/astral-app/astral/catalog-copy/";
const BLOCK_PAGE: &[u8] = b"<html>This address is blocked.</html>";

static COPY: OnceLock<PathBuf> = OnceLock::new();
static BLOCKED_WITH_A_PAGE: Mutex<bool> = Mutex::new(false);
static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

unsafe fn blocked_network(
    _: *mut c_void,
    url: *const c_char,
    length: usize,
    body: *mut AstralRustString,
) -> c_int {
    let url =
        String::from_utf8_lossy(unsafe { core::slice::from_raw_parts(url.cast::<u8>(), length) })
            .into_owned();
    ASKED.lock().unwrap().push(url.clone());

    let Some(file) = url.strip_prefix(SECOND) else {
        if *BLOCKED_WITH_A_PAGE.lock().unwrap() {
            unsafe { *body = optional(Some(BLOCK_PAGE.to_vec())) };
            return 200;
        }

        return 0;
    };

    match std::fs::read(COPY.get().unwrap().join(file)) {
        Ok(contents) => {
            unsafe { *body = optional(Some(contents)) };
            200
        }
        Err(_) => 404,
    }
}

unsafe fn nothing(_: *mut c_void) {}

unsafe fn installed(_: *mut c_void, _: c_int, _: *const c_char, _: usize) {}

fn take(string: AstralRustString) -> String {
    let text = String::from_utf8_lossy(unsafe {
        core::slice::from_raw_parts(string.bytes, string.length)
    })
    .into_owned();
    unsafe { astral_core::support::bridge::astral_rust_string_free(string) };

    text
}

fn refresh_until_ready() {
    unsafe { astral_marketplace_refresh(Some(nothing), core::ptr::null_mut(), None) };

    for _ in 0..200 {
        std::thread::sleep(Duration::from_millis(25));

        if take(astral_marketplace_state()) == "ready" {
            return;
        }
    }

    panic!("no catalog arrived");
}

fn listed(id: &str) -> Value {
    let catalog: Value = serde_json::from_str(&take(astral_marketplace_catalog())).unwrap();

    catalog["themes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not in {catalog}"))
        .clone()
}

fn install(package: &Value) -> Option<String> {
    let id = package["id"].as_str().unwrap().to_owned();
    let package = package.to_string();
    unsafe {
        astral_marketplace_install(
            package.as_ptr().cast(),
            package.len(),
            1,
            Some(nothing),
            core::ptr::null_mut(),
            None,
        );
    }

    let (sender, receiver) = std::sync::mpsc::channel();
    when_installed(
        &id,
        Box::new(move |failure| {
            let _ = sender.send(failure);
        }),
    );
    receiver.recv_timeout(Duration::from_secs(10)).unwrap()
}

fn theme(id: &str) -> String {
    format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\n\n[colors]\nbackground = \"#101010\"\n"
    )
}

fn write_copy(copy: &Path) {
    std::fs::create_dir_all(copy.join("themes")).unwrap();
    let files: BTreeMap<&str, String> = ["night", "changed", "unsigned"]
        .into_iter()
        .map(|id| (id, theme(id)))
        .collect();
    let mut index = "[astral]\nversion = \"1.0.0\"\nsequence = 9000\n".to_owned();

    for (id, contents) in &files {
        index += &format!(
            "\n[[themes]]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nbase = \"themes/{id}.toml\"\n"
        );

        if *id != "unsigned" {
            index += &format!("sha256 = \"{}\"\n", hex(&sha256(contents.as_bytes())));
        }

        std::fs::write(copy.join("themes").join(format!("{id}.toml")), contents).unwrap();
    }

    let changed = theme("changed").replace("#101010", "#ffffff");
    std::fs::write(copy.join("themes/changed.toml"), changed).unwrap();
    std::fs::write(copy.join("index.toml"), &index).unwrap();
    std::fs::write(copy.join("index.toml.sig"), signing::sign(index.as_bytes())).unwrap();
}

#[test]
fn only_the_catalog_has_a_second_address() {
    assert_eq!(
        reachable_address(&format!("{FIRST}index.toml.sig"), true),
        format!("{SECOND}index.toml.sig")
    );

    for (url, use_second_folder) in [
        ("https://astral.llc/catalog/index.toml", false),
        ("https://astral.llc/release.json", true),
        ("https://example.com/catalog/index.toml", true),
    ] {
        assert_eq!(reachable_address(url, use_second_folder), url);
    }
}

#[test]
fn a_blocked_catalog_comes_from_the_second_address_with_astrals_signature() {
    let root = std::env::temp_dir().join(format!("astral-second-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let state = root.join("state");
    std::fs::create_dir_all(&state).unwrap();
    let copy = COPY.get_or_init(|| root.join("copy"));
    write_copy(copy);

    let settings_path = state.join("settings.toml").to_string_lossy().into_owned();
    let settings =
        unsafe { astral_settings_open(settings_path.as_ptr().cast(), settings_path.len(), 0) };
    let key = signing::public_key();
    let state_text = state.to_string_lossy().into_owned();
    let resources = root.join("resources").to_string_lossy().into_owned();

    unsafe {
        astral_marketplace_configure(
            settings,
            state_text.as_ptr().cast(),
            state_text.len(),
            resources.as_ptr().cast(),
            resources.len(),
            key.as_ptr().cast(),
            key.len(),
            Some(blocked_network),
            core::ptr::null_mut(),
            Some(installed),
            core::ptr::null_mut(),
        );
    }

    for page in [false, true] {
        *BLOCKED_WITH_A_PAGE.lock().unwrap() = page;
        refresh_until_ready();

        assert_eq!(
            listed("night")["version"],
            "1.0.0",
            "blocked with a page: {page}"
        );
    }

    assert_eq!(ASKED.lock().unwrap()[0], format!("{FIRST}index.toml"));
    assert_eq!(install(&listed("night")), None);
    assert!(state.join("themes/night.toml").is_file());

    for id in ["changed", "unsigned"] {
        let failure = install(&listed(id));

        assert!(
            failure.is_some_and(|failure| failure.contains("signature")),
            "{id}"
        );
        assert!(!state.join(format!("themes/{id}.toml")).exists(), "{id}");
    }

    std::fs::write(copy.join("index.toml"), "[astral]\nsequence = 9999\n").unwrap();
    refresh_until_ready();

    assert_eq!(listed("night")["version"], "1.0.0");

    let _ = std::fs::remove_dir_all(&root);
}
