use astral_service::account::{
    DiscordProfile, StoredSession, account_of, avatar_url, device_name, is_session_id,
    return_allowed, session_entry,
};

fn profile(
    avatar: Option<&str>,
    global_name: Option<&str>,
    discriminator: Option<&str>,
) -> DiscordProfile {
    DiscordProfile {
        id: "224617799434108928".into(),
        username: "adrian".into(),
        global_name: global_name.map(Into::into),
        discriminator: discriminator.map(Into::into),
        avatar: avatar.map(Into::into),
    }
}

#[test]
fn the_display_name_falls_back_to_the_username() {
    assert_eq!(
        account_of(&profile(None, Some("Adrian"), None)).name,
        "Adrian"
    );
    assert_eq!(account_of(&profile(None, Some(""), None)).name, "adrian");
    assert_eq!(account_of(&profile(None, None, None)).name, "adrian");
}

#[test]
fn avatars_use_the_cdn_and_animated_ones_are_gifs() {
    assert!(avatar_url(&profile(Some("abc"), None, None)).ends_with("/224617799434108928/abc.png"));
    assert!(avatar_url(&profile(Some("a_abc"), None, None)).ends_with("/a_abc.gif"));
    assert!(
        avatar_url(&profile(None, None, Some("0")))
            .starts_with("https://cdn.discordapp.com/embed/avatars/")
    );
    assert!(avatar_url(&profile(None, None, Some("1337"))).ends_with("/2.png"));
}

#[test]
fn web_sign_in_only_returns_to_astral_pages() {
    assert!(return_allowed("https://astral.llc/playground/"));
    assert!(return_allowed(
        "http://localhost:4317/playground/index.html"
    ));
    assert!(!return_allowed("https://evil.example/steal"));
    assert!(!return_allowed("javascript:alert(1)"));
}

#[test]
fn a_listed_session_names_its_device_and_hides_the_token_hash() {
    let hash = "0123456789abcdef".repeat(4);

    let stored = StoredSession {
        token_hash: hash.clone(),
        device: Some("iPhone SE".into()),
        created_at: 1.0,
        used_at: 2.0,
    };

    let entry = session_entry(&stored, &hash);
    assert_eq!(entry.id, "0123456789abcdef");
    assert!(entry.current && is_session_id(&entry.id));
    assert!(!session_entry(&stored, "other").current);
    assert!(!is_session_id("0123456789abcde%"));
}

#[test]
fn device_names_are_short_and_plain() {
    assert_eq!(device_name(Some(" Pixel\n9 ")).as_deref(), Some("Pixel9"));
    assert_eq!(
        device_name(Some(&"x".repeat(500))).map(|name| name.len()),
        Some(64)
    );
    assert_eq!(device_name(Some("  ")), None);
    assert_eq!(device_name(None), None);
}
