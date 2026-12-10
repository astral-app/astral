use astral_core::plugins::revocations::{entries, reason};
use serde_json::json;

#[test]
fn only_listed_versions_are_revoked() {
    let catalog = json!({"revoked": [
        {"id": "astral.bad", "versions": ["1.0.0", "1.0.1"], "reason": "Crashes on launch"},
        {"id": "astral.broken"}
    ]});

    assert_eq!(
        reason(&catalog, "astral.bad", "1.0.1").as_deref(),
        Some("Crashes on launch")
    );
    assert_eq!(reason(&catalog, "astral.bad", "1.0.2"), None);
    assert_eq!(reason(&catalog, "astral.other", "1.0.0"), None);
    assert_eq!(entries(&catalog).as_array().map(Vec::len), Some(1));
}
