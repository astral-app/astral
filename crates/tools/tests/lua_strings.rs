use astral_tools::lua_strings::{is_user_text, untranslated};

fn texts(source: &str) -> Vec<String> {
    untranslated(source)
        .into_iter()
        .map(|literal| literal.text)
        .collect()
}

#[test]
fn sentences_and_titles_are_user_text() {
    assert!(is_user_text("Hidden user IDs"));
    assert!(is_user_text("Slowmode"));
    assert!(is_user_text("Copied {count} items"));
}

#[test]
fn keys_hosts_and_identifiers_are_not_user_text() {
    for text in [
        "GIFT",
        "VOICE_MESSAGE",
        "manti.vendicated.dev",
        "https://x.dev/a b",
        "users",
        "{name}",
        "%",
        "a",
    ] {
        assert!(!is_user_text(text), "{text}");
    }
}

#[test]
fn ui_calls_settings_and_fields_are_checked() {
    let source = r#"
astral.settings.section("Enhanced Blocking"):text("users", "Hidden user IDs", "", t("USERS_SUBTITLE"))
astral.ui.toast(t("TITLE"), "Could not copy the link")
astral.toasts.show({ title = "Slowmode", content = t("WAITING") })
local same = value == "Not a field"
-- astral.ui.toast("Commented out text")
astral.settings.switch("enabled", t("ENABLED"))
"#;
    assert_eq!(
        texts(source),
        [
            "Enhanced Blocking",
            "Hidden user IDs",
            "Could not copy the link",
            "Slowmode"
        ]
    );
}

#[test]
fn translated_and_concatenated_strings_pass() {
    let source = r#"astral.ui.toast(t("TITLE"), t("BODY", { name = "Some name" }))
astral.ui.toast("Prefix " .. name)"#;
    assert!(texts(source).is_empty());
}

