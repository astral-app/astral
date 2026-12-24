use astral_core::diagnostics::privacy::sanitize;
use astral_core::support::crypto::{hex, sha256};

use astral_core::support::files::{
    is_contained_relative, join_path, list_directory, resolve_inside, write_atomically,
};

use astral_core::support::toml_json::parse;
use serde_json::json;

#[test]
fn hashes_match_known_digests() {
    assert_eq!(
        hex(&sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(hex(&sha256(&[b'a'; 1000])).len(), 64);
}

#[test]
fn paths_stay_inside() {
    assert_eq!(join_path(b"/a", b"b"), b"/a/b");
    assert_eq!(join_path(b"/a/", b"b"), b"/a/b");
    assert_eq!(join_path(b"/a", b"/b"), b"/b");
    assert!(is_contained_relative(b"a/b"));
    assert!(!is_contained_relative(b"a/../b"));
    assert!(!is_contained_relative(b"./a"));
    assert!(!is_contained_relative(b"/a"));
    let directory = std::env::temp_dir().join(format!("astral-files-{}", std::process::id()));
    let root = directory.to_string_lossy().into_owned();
    assert!(write_atomically(
        &directory.join("nested/file.txt"),
        b"hello"
    ));
    assert_eq!(
        std::fs::read(directory.join("nested/file.txt")).unwrap(),
        b"hello"
    );
    assert_eq!(list_directory(&directory), vec![b"nested".to_vec()]);
    assert!(resolve_inside(root.as_bytes(), b"nested/file.txt").is_some());
    assert!(resolve_inside(root.as_bytes(), b"nested/../../escape").is_none());
    assert!(resolve_inside(root.as_bytes(), b"../escape").is_none());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn diagnostics_drop_secrets() {
    let cleaned = sanitize(b"token: abc123 at /var/mobile/Containers/x https://a.b/c?d=e");
    assert_eq!(
        cleaned,
        "token: [redacted] at [private path] https://a.b/c?[redacted]"
    );
}

#[test]
fn toml_becomes_json() {
    let value = parse("name = \"x\"\n[table]\ncount = 3\nratio = 1.5\nlist = [true]\n").unwrap();
    assert_eq!(
        value.to_string(),
        r#"{"name":"x","table":{"count":3,"ratio":1.5,"list":[true]}}"#
    );
    assert!(parse("= broken").is_none());
}

#[test]
fn formats_numbers_like_printf_general() {
    use astral_core::settings::pages::general;

    for (value, expected) in [
        (0.5, "0.5"),
        (0.25, "0.25"),
        (1.0 / 3.0, "0.333333"),
        (12.345_678, "12.3457"),
        (0.000_123_4, "0.0001234"),
        (0.000_012_34, "1.234e-05"),
        (1_234_567.0, "1.23457e+06"),
        (-2.5, "-2.5"),
    ] {
        assert_eq!(general(value), expected);
    }
}

#[test]
fn a_shared_report_hides_discord_ids_and_keeps_other_numbers() {
    use astral_core::diagnostics::reports::shareable;
    let id = "9".repeat(18);
    let report = json!({
        "title": format!("snapshot:{id}"),
        "detail": format!("user_{id}, <@{id}> 0x12345678901234567 0.30000000000000004 1766590000000"),
        "time": 1_766_590_000_i64,
        "environment": { "plugins": [format!("a@{id}")] }
    });
    assert_eq!(
        shareable(&report),
        json!({
            "title": "snapshot:[id]",
            "detail": "user_[id], <@[id]> 0x12345678901234567 0.30000000000000004 1766590000000",
            "time": 1_766_590_000_i64,
            "environment": { "plugins": ["a@[id]"] }
        })
    );
}
