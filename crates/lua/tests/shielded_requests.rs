use astral_lua::host::http::shielded;

#[test]
fn sign_in_and_mfa_requests_are_shielded() {
    assert!(shielded("POST", "/api/v9/auth/login", b"{}"));
    assert!(shielded("POST", "/api/v10/auth/mfa/totp", b"{}"));
    assert!(shielded(
        "POST",
        "/api/v9/oauth2/authorize?client_id=1",
        b"{}"
    ));
    assert!(shielded("POST", "/api/v9/users/@me/mfa/totp/enable", b"{}"));
    assert!(shielded("POST", "/api/v9/users/@me/delete", b"{}"));
    assert!(shielded("POST", "/auth/register", b"{}"));
}

#[test]
fn an_account_edit_is_shielded_only_when_it_carries_a_password() {
    assert!(shielded(
        "PATCH",
        "/api/v9/users/@me",
        br#"{"password":"x","username":"y"}"#
    ));
    assert!(!shielded("PATCH", "/api/v9/users/@me", br#"{"bio":"hi"}"#));
}

#[test]
fn ordinary_requests_reach_plugins() {
    assert!(!shielded("GET", "/api/v9/users/@me", b""));
    assert!(!shielded(
        "POST",
        "/api/v9/channels/1/messages",
        br#"{"content":"/auth/x"}"#
    ));
    assert!(!shielded("GET", "/api/v9/guilds/1/members", b""));
}

#[test]
fn other_spellings_of_a_shielded_route_are_shielded() {
    for path in [
        "/api/v9/%61uth/login",
        "/api/v9//auth/login",
        "/api/v9/channels/../auth/login",
        "/api/v9/channels/%2e%2e/auth/login",
        "/api/v9/Users/@me/%64elete",
        "/api/v9/users/@me/password/",
    ] {
        assert!(shielded("POST", path, b"{}"), "{path}");
    }
}
