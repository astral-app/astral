use astral_core::lua::host::scopes::{Mode, Scope};
use serde_json::json;

fn scope(mode: Mode) -> Scope {
    Scope {
        mode,
        guilds: vec!["10".into()],
        channels: vec!["20".into()],
    }
}

#[test]
fn only_and_except_match_a_server_or_a_channel() {
    let only = scope(Mode::Only);
    assert!(only.allows(Some("10"), Some("99")));
    assert!(only.allows(None, Some("20")));
    assert!(!only.allows(Some("11"), Some("21")));

    let except = scope(Mode::Except);
    assert!(!except.allows(Some("10"), Some("99")));
    assert!(except.allows(Some("11"), Some("21")));
}

#[test]
fn events_with_no_place_and_empty_lists_are_never_limited() {
    assert!(scope(Mode::Only).allows(None, None));
    let empty = Scope {
        mode: Mode::Only,
        ..Scope::default()
    };
    assert!(!empty.limits());
    assert!(Scope::default().allows(Some("1"), Some("2")));
}

#[test]
fn stored_scopes_keep_only_snowflakes() {
    let parsed = Scope::parse(&json!({
        "mode": "except",
        "guilds": ["10", "not-an-id", ""],
        "channels": ["20", 30],
    }));

    assert_eq!(parsed.mode, Mode::Except);
    assert_eq!(parsed.guilds, ["10"]);
    assert_eq!(parsed.channels, ["20"]);
    assert_eq!(Scope::parse(&parsed.to_json()), parsed);
}
