use astral_service::moderation::{is_author, reply_text};
use astral_service::reviews::{rounded, submission};

#[test]
fn reviews_need_one_to_five_stars_and_a_short_body() {
    let review = submission(br#"{"rating": 4, "body": "  Works well  "}"#).expect("review");
    assert_eq!((review.rating, review.body.as_str()), (4, "Works well"));
    assert!(submission(br#"{"rating": 5}"#).is_ok_and(|review| review.body.is_empty()));
    assert_eq!(
        submission(br#"{"rating": 0}"#).err(),
        Some("A rating is 1 to 5 stars.")
    );
    assert_eq!(
        submission(br#"{"rating": 6}"#).err(),
        Some("A rating is 1 to 5 stars.")
    );
    let long = format!(r#"{{"rating": 3, "body": "{}"}}"#, "a".repeat(1001));
    assert_eq!(
        submission(long.as_bytes()).err(),
        Some("A review is at most 1000 characters.")
    );
    assert_eq!(submission(b"nope").err(), Some("Not a review."));
}

#[test]
fn averages_round_to_one_decimal() {
    assert!((rounded(4.333) - 4.3).abs() < f64::EPSILON);
    assert!((rounded(4.25) - 4.3).abs() < f64::EPSILON);
}

#[test]
fn reviews_name_the_version_they_are_about() {
    let version = |text: &str| submission(text.as_bytes()).expect("review").version;
    assert_eq!(
        version(r#"{"rating": 4, "version": "1.0.3"}"#).as_deref(),
        Some("1.0.3")
    );
    assert_eq!(version(r#"{"rating": 4, "version": "a b"}"#), None);
    assert_eq!(version(r#"{"rating": 4}"#), None);
}

#[test]
fn only_authors_the_catalog_names_may_reply() {
    let catalog = include_str!("../../../packages/catalog/index.toml");
    let author = "224617799434108928";
    assert!(is_author(catalog, "astral.fix-gif-download", author));
    assert!(!is_author(catalog, "astral.fix-gif-download", "1"));
    assert!(!is_author(catalog, "astral.unknown", author));
    assert!(!is_author("not toml", "astral.fix-gif-download", author));
    assert!(!is_author("[[plugins]]\nid = \"a\"", "a", ""));
}

#[test]
fn an_empty_reply_takes_the_reply_back() {
    assert_eq!(reply_text(" Fixed \n"), Ok(Some("Fixed".to_owned())));
    assert_eq!(reply_text("  "), Ok(None));
    assert!(reply_text(&"a".repeat(1001)).is_err());
}
