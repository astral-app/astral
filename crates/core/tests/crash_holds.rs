use astral_core::plugins::crash_holds::{held, is_suspect, with_hold, without_hold};
use serde_json::json;

#[test]
fn reads_only_identifiers() {
    assert_eq!(
        held(Some(&json!(["astral.a", 3, "astral.b"]))),
        ["astral.a", "astral.b"]
    );
    assert!(held(None).is_empty());
}

#[test]
fn holds_a_plugin_once() {
    let held = with_hold(with_hold(Vec::new(), "astral.a"), "astral.a");
    assert_eq!(held, ["astral.a"]);
}

#[test]
fn releases_only_a_held_plugin() {
    let held = vec!["astral.a".to_owned(), "astral.b".to_owned()];
    assert_eq!(
        without_hold(held.clone(), "astral.a"),
        Some(vec!["astral.b".to_owned()])
    );
    assert_eq!(without_hold(held, "astral.c"), None);
}

#[test]
fn only_the_same_addon_twice_in_a_row_is_suspected() {
    assert!(!is_suspect(None, "astral.a"));
    assert!(!is_suspect(Some(&json!("")), "astral.a"));
    assert!(!is_suspect(Some(&json!("astral.b")), "astral.a"));
    assert!(is_suspect(Some(&json!("astral.a")), "astral.a"));
}
