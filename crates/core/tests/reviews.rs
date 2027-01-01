use astral_core::plugins::reviews::{
    Listing, Rating, Reported, Review, own_review, rating, read_reported, remember_listing, stars,
    summary,
};

use astral_core::settings::reported_reviews_page::reported_section;
use astral_core::settings::review_page::{Viewer, review_sections};
use astral_core::settings::reviews_page::review_text;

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

fn review(extra: &serde_json::Value) -> Review {
    let mut review = serde_json::json!({
        "author_id": "2", "author": "bot", "rating": 4, "body": "Nice", "updated_at": 2,
    });
    review
        .as_object_mut()
        .expect("object")
        .extend(extra.as_object().expect("object").clone());
    serde_json::from_value(review).expect("review")
}

#[test]
fn a_review_shows_its_version_and_the_authors_reply() {
    let text = review_text(&review(&serde_json::json!({
        "version": "1.0.3", "reply": "Fixed", "reply_author": "adrian",
    })));
    assert!(text.starts_with("Nice\nv1.0.3 · "));
    assert!(text.ends_with("\nReply from adrian: Fixed"));
    assert!(!review_text(&review(&serde_json::json!({}))).contains('v'));
}

#[test]
fn a_reply_to_what_a_review_said_before_says_so() {
    let replied = |replied_at: i64| {
        review_text(&review(&serde_json::json!({
            "updated_at": 5_000, "reply": "Thanks", "reply_author": "adrian", "reply_at": replied_at,
        })))
    };

    assert!(replied(6_000).ends_with("\nReply from adrian: Thanks"));
    assert!(replied(4_000).contains("earlier version of this review"));
}

#[test]
fn what_a_review_offers_depends_on_who_looks() {
    let keys = |viewer: Viewer| {
        let page = review_sections(&review(&serde_json::json!({"reply": "Hi"})), viewer);
        page.rows().map(|row| row.key.clone()).collect::<Vec<_>>()
    };

    assert_eq!(keys(Viewer::Reviewer), ["review"]);
    assert_eq!(keys(Viewer::SignedOut), ["review", "hide", "sign-in"]);
    assert_eq!(
        keys(Viewer::Reader),
        [
            "review",
            "hide",
            "report.spam",
            "report.abuse",
            "report.off_topic"
        ]
    );
    assert_eq!(
        keys(Viewer::AddonAuthor)[..4],
        ["review", "reply", "delete-reply", "hide"]
    );
}

#[test]
fn a_reported_review_can_be_kept_or_hidden_and_a_hidden_one_shown() {
    let Reported::Listed(listed) = read_reported(Ok(serde_json::json!({"reviews": [
        {"addon_id": "astral.a", "author_id": "2", "author": "bot", "image": null, "rating": 1, "body": "x", "updated_at": 2, "version": null, "hidden": 0, "reports": 2, "reasons": "spam,abuse"},
        {"addon_id": "astral.a", "author_id": "3", "author": "bob", "image": null, "rating": 1, "body": "x", "updated_at": 2, "version": null, "hidden": 1, "reports": 0, "reasons": null},
    ]}))) else {
        panic!("the list reads");
    };

    let keys = |index: usize| {
        reported_section(index, &listed[index])
            .rows
            .iter()
            .map(|row| row.key.clone())
            .collect::<Vec<_>>()
    };

    assert_eq!(keys(0), ["reported.0", "keep.0", "hide.0"]);
    assert_eq!(keys(1), ["reported.1", "keep.1"]);
}
