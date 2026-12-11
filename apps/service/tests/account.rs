use astral_service::account::{DiscordProfile, account_of, avatar_url, return_allowed};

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
