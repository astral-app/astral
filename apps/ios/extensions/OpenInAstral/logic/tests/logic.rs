use open_in_astral_logic::links::{
    Settings, links, page_action, popup_change, safe_url_scheme, transform_url,
};

use open_in_astral_logic::login::{capture, handoff, remaining, restore};
use open_in_astral_logic::request::handle;

fn settings() -> Settings {
    Settings::default()
}

#[test]
fn discord_links_open_in_astral() {
    let settings = settings();

    for (url, want) in [
        (
            "https://discord.com/channels/1/2",
            Some("astral://discord.com/channels/1/2"),
        ),
        (
            "https://discord.com/channels/1/2?x=1#top",
            Some("astral://discord.com/channels/1/2?x=1#top"),
        ),
        (
            "https://canary.discord.com/users/9",
            Some("astral://discord.com/users/9"),
        ),
        (
            "https://discord.gg/abc",
            Some("astral://discord.com/invite/abc"),
        ),
        (
            "https://discord.com/invite/a%20b",
            Some("astral://discord.com/invite/a%2520b"),
        ),
        (
            "https://Discord.GG:443/xyz",
            Some("astral://discord.com/invite/xyz"),
        ),
        ("https://discord.com", Some("astral://discord.com/")),
        ("http://discord.com/channels/1", None),
        ("https://notdiscord.com/channels/1", None),
        ("https://discord.com.evil.net/channels/1", None),
        ("https://discord.gg/", None),
        ("not a url", None),
    ] {
        assert_eq!(transform_url(url, &settings).as_deref(), want, "{url}");
    }
}

#[test]
fn switched_off_kinds_stay_in_safari() {
    let mut settings = settings();
    settings.enable_invites = false;
    settings.enable_users = false;
    assert_eq!(transform_url("https://discord.gg/abc", &settings), None);
    assert_eq!(
        transform_url("https://discord.com/users/1", &settings),
        None
    );
    assert!(transform_url("https://discord.com/channels/1", &settings).is_some());
}

#[test]
fn only_safe_url_schemes_are_used() {
    let mut settings = settings();

    for (scheme, want) in [
        ("discord", "discord"),
        (" my-app+x ", "my-app+x"),
        ("javascript", "astral"),
        ("DATA", "astral"),
        ("1bad", "astral"),
        ("", "astral"),
    ] {
        settings.url_scheme = scheme.to_owned();
        assert_eq!(safe_url_scheme(&settings), want, "{scheme}");
    }
}

#[test]
fn pages_redirect_for_invites_or_instant_open_and_show_the_banner() {
    let mut settings = settings();
    let invite = page_action("https://discord.gg/abc", &settings, false);
    assert!(invite.redirect && invite.banner);
    let channel = page_action("https://discord.com/channels/1/2", &settings, false);
    assert!(!channel.redirect && channel.banner);
    assert!(
        page_action("https://discord.com/channels/1/2", &settings, true)
            .open
            .is_none()
    );
    assert!(
        page_action("https://example.com/", &settings, false)
            .open
            .is_none()
    );
    settings.instant_open = true;
    assert!(page_action("https://discord.com/channels/1/2", &settings, false).redirect);
}

#[test]
fn link_batches_answer_in_order() {
    let urls = vec![
        "https://example.com".to_owned(),
        "https://discord.gg/q".to_owned(),
    ];
    assert_eq!(
        links(&urls, &settings()),
        vec![None, Some("astral://discord.com/invite/q".to_owned())]
    );
}

#[test]
fn browser_login_sessions_capture_restore_and_expire() {
    let session = capture("#astral-browser-login=abc%20d&x=1", 1000.0).expect("captured");
    assert_eq!(session.state, "abc d");
    assert_eq!(capture("#other=1", 1000.0), None);
    assert_eq!(
        capture(
            &format!("#astral-browser-login={}", "a".repeat(129)),
            1000.0
        ),
        None
    );
    let stored = serde_json::to_string(&session).unwrap();
    assert_eq!(restore(&stored, 1000.0 + 600_000.0), Some(session.clone()));
    assert_eq!(restore(&stored, 1000.0 + 600_001.0), None);
    assert_eq!(restore("{bad", 0.0), None);
    assert!((remaining(1000.0, 101_000.0) - 500_000.0).abs() < f64::EPSILON);
    assert!(remaining(0.0, 700_000.0).abs() < f64::EPSILON);
}

#[test]
fn the_handoff_url_matches_url_search_params() {
    assert_eq!(
        handoff("token-token-token-token", "key key key key!").as_deref(),
        Some(
            "astral://?handoff_token=token-token-token-token&handoff_key=key+key+key+key%21&redirect_to=astral%3A%2F%2F-%2Fchannels%2F%40me"
        )
    );
    assert_eq!(handoff("short", "key key key key!"), None);
    assert_eq!(handoff("token-token-token-token", "short"), None);
}

#[test]
fn turning_off_both_open_modes_keeps_one() {
    assert_eq!(
        popup_change("showBanner", false, true, false),
        vec![
            ("instantOpen".to_owned(), true),
            ("showBanner".to_owned(), false)
        ]
    );
    assert_eq!(
        popup_change("instantOpen", false, false, true),
        vec![
            ("showBanner".to_owned(), true),
            ("instantOpen".to_owned(), false)
        ]
    );
    assert_eq!(
        popup_change("enableUsers", false, true, false),
        vec![("enableUsers".to_owned(), false)]
    );
}

#[test]
fn requests_answer_as_json() {
    assert_eq!(
        handle(
            r#"{"op":"links","urls":["https://discord.gg/z"],"settings":{"urlScheme":"discord"}}"#
        ),
        r#"{"ok":["discord://discord.com/invite/z"]}"#
    );
    assert_eq!(
        handle(r#"{"op":"discord_page","url":"https://ptb.discord.com/login"}"#),
        r#"{"ok":true}"#
    );
    assert_eq!(
        handle(r#"{"op":"discord_page","url":"https://discord.gg/x"}"#),
        r#"{"ok":false}"#
    );
    assert!(handle(r#"{"op":"nope"}"#).starts_with(r#"{"error":"#));
}
