use astral_crash_intake::crash::Crash;
use astral_crash_intake::issue_text::{
    body, issue_signature, marked, mask_ids, outdated, signature, title,
};
use serde_json::json;

const DETAIL: &str = "Signal 6\n#0 0x1fcb6c200 libsystem_kernel.dylib + 0x7200 UUID AA\n#1 0x10 Discord + 0x40 UUID BB\n#2 0x20 astral.dylib + 0x50";

fn crash() -> Crash {
    let report = json!({
        "kind": "crash", "title": "Boom | @someone", "detail": DETAIL, "plugin": "astral.badges", "hook": "", "frame": "",
        "environment": { "platform": "ios", "astral": "0.96.0", "discord": "361.0 (1)", "phoenix": "361.0 (1)",
            "plugin_versions": ["astral.a@1.0.0", "astral.b@2.0.0"], "locale": "@everyone" },
    });
    let mut crash = Crash::first(&report);
    crash.note(&report);

    crash
}

#[test]
fn discord_ids_are_hidden_but_addresses_and_fractions_are_not() {
    assert_eq!(mask_ids("user 123456789012345678, ok"), "user [id], ok");
    assert_eq!(
        mask_ids("0x12345678901234567 0.12345678901234567"),
        "0x12345678901234567 0.12345678901234567"
    );
    assert_eq!(
        mask_ids("1234567890123456 123456789012345678901"),
        "1234567890123456 123456789012345678901"
    );
    assert_eq!(mask_ids("é123456789012345678é"), "é[id]é");
}

#[test]
fn an_issue_is_found_again_by_its_mark_and_its_frames() {
    let text = body("0123456789abcdef", &crash());

    assert_eq!(marked(&text), Some("0123456789abcdef"));
    assert_eq!(issue_signature(&text), signature("crash", DETAIL));
    assert_eq!(
        signature("crash", DETAIL).as_deref(),
        Some("crash\nSignal 6\nDiscord 0x40 BB\nastral.dylib 0x50 ")
    );
    assert_eq!(signature("plugin", "no frames here"), None);
}

#[test]
fn an_issue_says_what_was_reported_and_calls_on_nobody() {
    let text = body("0123456789abcdef", &crash());

    assert!(text.contains("**crash** · reported 1 time(s) · astral 0.96.0\n\n- Plugin: `astral.badges`\n- Discord: 361.0 (1) · Phoenix 361.0 (1)\n\n```\nSignal 6"));
    assert!(text.contains("| plugin_versions | astral.a@1.0.0, astral.b@2.0.0 |"));
    assert!(!text.contains("@everyone"));
    assert!(!title(&crash()).contains("@someone"));
}

#[test]
fn only_a_crash_of_older_versions_is_outdated() {
    let versions = ["0.9.0".to_owned(), "0.10.0".to_owned()];

    assert_eq!(outdated(&versions, "0.11.0"), Some("0.10.0"));
    assert_eq!(outdated(&versions, "0.10.0"), None);
    assert_eq!(outdated(&versions, ""), None);
}
