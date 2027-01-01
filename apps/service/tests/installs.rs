use astral_service::installs::{is_addon_id, seen_key};

#[test]
fn addon_ids_are_lowercase_dotted_names() {
    assert!(is_addon_id("astral.message-logger"));
    assert!(!is_addon_id(""));
    assert!(!is_addon_id("Astral.Logger"));
    assert!(!is_addon_id("../etc"));
    assert!(!is_addon_id(&"a".repeat(65)));
}

#[test]
fn seen_keys_hide_the_address_and_differ_per_addon() {
    let first = seen_key("secret", 1, "astral.a", "203.0.113.7");
    assert!(!first.contains("203.0.113.7"));
    assert_ne!(first, seen_key("secret", 1, "astral.b", "203.0.113.7"));
    assert_eq!(first, seen_key("secret", 1, "astral.a", "203.0.113.7"));
}

#[test]
fn seen_keys_change_every_day_and_need_the_secret() {
    let first = seen_key("secret", 1, "astral.a", "203.0.113.7");
    assert_ne!(first, seen_key("secret", 2, "astral.a", "203.0.113.7"));
    assert_ne!(first, seen_key("other", 1, "astral.a", "203.0.113.7"));
}
