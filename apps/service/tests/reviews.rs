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
