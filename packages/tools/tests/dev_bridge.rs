use astral_tools::dev_bridge::allowed_origin;

#[test]
fn only_the_playground_and_local_pages_may_push() {
    assert!(allowed_origin("https://astral.llc"));
    assert!(allowed_origin("http://localhost:5173"));
    assert!(allowed_origin("http://127.0.0.1:4173"));
    assert!(!allowed_origin("https://astral.llc.example.com"));
    assert!(!allowed_origin("http://localhost:5173.evil.test"));
    assert!(!allowed_origin("http://localhost:"));
    assert!(!allowed_origin("https://example.com"));
    assert!(!allowed_origin(""));
}
