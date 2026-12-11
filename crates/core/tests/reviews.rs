use astral_core::plugins::reviews::{
    Listing, Rating, own_review, rating, remember_listing, stars, summary,
};

#[test]
fn listings_parse_and_feed_card_ratings() {
    let listing: Listing = serde_json::from_value(serde_json::json!({
        "rating": {"count": 2, "average": 4.5},
        "reviews": [
            {"author_id": "1", "author": "adrian", "image": null, "rating": 5, "body": "Great", "updated_at": 1},
            {"author_id": "2", "author": "bot", "rating": 4, "updated_at": 2}
        ]
    }))
    .expect("listing");

    remember_listing("astral.reviewed", listing.clone());

    assert_eq!(
        rating("astral.reviewed"),
        Some(Rating {
            count: 2,
            average: 4.5
        })
    );
    assert_eq!(rating("astral.unreviewed"), None);
    assert_eq!(
        own_review(&listing, "2").map(|review| review.body),
        Some(String::new())
    );
    assert_eq!(own_review(&listing, "3"), None);
    assert_eq!(
        summary(Rating {
            count: 12,
            average: 4.25
        }),
        "★ 4.2 · 12"
    );
    assert_eq!(stars(3), "★★★☆☆");
    assert_eq!(stars(9), "★★★★★");
}
