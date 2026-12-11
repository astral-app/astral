use std::collections::BTreeMap;

use astral_core::diagnostics::locate::PATTERNS;
use astral_tools::compat::{self, CompatResult, expiring_signatures, signature_reviews};

#[test]
fn every_signature_has_a_review_window() {
    let reviews = signature_reviews();

    for pattern in PATTERNS {
        let review = reviews
            .get(pattern.name)
            .unwrap_or_else(|| panic!("{} has no entry in compat-signatures.toml", pattern.name));
        assert!(review.expires > review.verified, "{}", pattern.name);
    }
}

fn matched(names: &[&str]) -> BTreeMap<String, usize> {
    names.iter().map(|name| ((*name).to_owned(), 1)).collect()
}

#[test]
fn signatures_expire_at_their_review_build() {
    let reviews = signature_reviews();
    let (name, review) = reviews.iter().next().expect("a signature");
    let patterns = matched(&[name, "unlisted signature"]);

    let before = (review.expires - 1).to_string();
    assert_eq!(
        expiring_signatures(&before, &patterns),
        ["unlisted signature"]
    );

    let due = review.expires.to_string();
    let expiring = expiring_signatures(&due, &patterns);
    assert!(expiring.contains(name), "{expiring:?}");

    assert!(expiring_signatures("unknown", &patterns).is_empty());
}

#[test]
fn the_report_names_signatures_due_for_review() {
    let result = CompatResult {
        phoenix: true,
        supported: true,
        build: "999999".into(),
        expiring: vec!["unlisted signature".into()],
        ..CompatResult::default()
    };

    let report = compat::report(&result, None);

    assert!(
        report.contains("unlisted signature: never reviewed"),
        "{report}"
    );
}
