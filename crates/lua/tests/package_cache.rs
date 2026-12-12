use astral_lua::plugins::package::{Limits, load};
use astral_lua::plugins::package_cache::{configure, save};
use std::fs;
use std::path::{Path, PathBuf};

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "astral-package-cache-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("i18n")).unwrap();
    fs::create_dir_all(root.join("lib")).unwrap();
    fs::write(
        root.join("manifest.toml"),
        "id = \"astral.cache-test\"\nname = \"Cache test\"\nversion = \"1.0.0\"\nmin_api_version = \"0.1.0\"\npermissions = [\"storage\", \"network\"]\ndepends = [{ id = \"astral.other\", version = \">=1.2\" }]\n",
    )
    .unwrap();
    fs::write(root.join("main.lua"), "return true").unwrap();
    fs::write(root.join("lib/helper.lua"), "return 1").unwrap();
    fs::write(root.join("i18n/en-US.toml"), "GREETING = \"Hello\"\n").unwrap();
    fs::write(root.join("signature"), "signed").unwrap();
    root
}

fn loaded(root: &Path) -> astral_lua::plugins::package::Package {
    load(
        root.to_str().unwrap(),
        &["en-US".to_owned()],
        Limits::default(),
    )
    .expect("loads")
}

fn touch_manifest(root: &Path, text: &str) {
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(root.join("manifest.toml"), text).unwrap();
}

#[test]
fn signed_packages_load_the_same_from_the_cache() {
    let state = folder("state");
    configure(&state);
    let root = folder("same");
    let parsed = loaded(&root);
    let cached = loaded(&root);

    assert_eq!(
        (
            &cached.identifier,
            &cached.version,
            &cached.permissions,
            &cached.source
        ),
        (
            &parsed.identifier,
            &parsed.version,
            &parsed.permissions,
            &parsed.source
        )
    );
    assert_eq!(
        cached.strings.get("GREETING").map(String::as_str),
        Some("Hello")
    );
    assert_eq!(cached.string_ids, parsed.string_ids);
    assert_eq!(cached.depends, parsed.depends);
    assert_eq!(cached.min_api_version, parsed.min_api_version);
    assert_eq!(
        cached
            .modules
            .get("lib.helper")
            .and_then(|module| module.code())
            .map(|(source, _)| source.to_vec()),
        Some(b"return 1".to_vec())
    );

    save();
    assert!(state.join("packages.bin").is_file());
}

#[test]
fn a_changed_manifest_or_signature_parses_again() {
    let root = folder("changed");
    assert_eq!(loaded(&root).version, "1.0.0");

    touch_manifest(
        &root,
        "id = \"astral.cache-test\"\nname = \"Cache test\"\nversion = \"1.0.1\"\nmin_api_version = \"0.1.0\"\n",
    );
    assert_eq!(loaded(&root).version, "1.0.1");

    fs::write(root.join("i18n/en-US.toml"), "GREETING = \"Hi\"\n").unwrap();
    fs::write(root.join("signature"), "signed again").unwrap();
    assert_eq!(
        loaded(&root).strings.get("GREETING").map(String::as_str),
        Some("Hi")
    );

    fs::remove_file(root.join("signature")).unwrap();
    touch_manifest(
        &root,
        "id = \"astral.cache-test\"\nname = \"Unsigned\"\nversion = \"2.0.0\"\nmin_api_version = \"0.1.0\"\n",
    );
    assert_eq!(loaded(&root).name, "Unsigned");
}
