use astral_service::publish_sign_in::{return_allowed, with_token};

#[test]
fn returns_only_to_the_studio_origins() {
    assert!(return_allowed("https://astral.llc/studio"));
    assert!(return_allowed("http://localhost:5197/studio"));
    assert!(!return_allowed("https://astral.llc.evil.example/studio"));
    assert!(!return_allowed(
        "https://astral.llc/studio#github-token=stolen"
    ));
    assert!(!return_allowed("javascript:alert(1)"));
}

#[test]
fn hands_the_token_back_in_the_fragment() {
    assert_eq!(
        with_token("https://astral.llc/studio", "ghu_example"),
        "https://astral.llc/studio#github-token=ghu_example"
    );
}
