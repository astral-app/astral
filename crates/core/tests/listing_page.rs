use astral_core::plugins::listing_details::{has_page, parse};
use astral_core::plugins::reviews;
use astral_core::settings::listing_page::{self, by_the_same_authors};
use serde_json::{Value, json};

fn by(key: &str, author: &str) -> (String, Value) {
    (
        key.to_owned(),
        json!({ "authors": [{ "id": author, "name": author }] }),
    )
}

#[test]
fn a_page_shows_only_pictures_and_sounds_from_astrals_own_site() {
    let details = parse(
        json!({
            "about": "Chimes.",
            "pictures": ["https://astral.llc/catalog/pages/a.webp", "https://elsewhere.test/a.webp"],
            "sounds": [{ "name": "ping", "source": "https://elsewhere.test/ping.m4a" }],
            "later": true,
        })
        .to_string()
        .as_bytes(),
    )
    .expect("a readable page");

    assert_eq!(details.about, "Chimes.");
    assert_eq!(
        details.pictures,
        ["https://astral.llc/catalog/pages/a.webp"]
    );
    assert!(details.sounds.is_empty());
    assert!(parse(b"<html>").is_none());
}

#[test]
fn addons_from_other_repositories_ask_for_no_page() {
    assert!(has_page(&json!({ "base": "plugins/astral.a/" })));
    assert!(!has_page(&json!({ "base": "https://elsewhere.test/a/" })));
}

#[test]
fn a_page_lists_what_else_its_authors_made() {
    let listed = [by("plugin.a", "1"), by("theme.b", "1"), by("plugin.c", "2")];

    assert_eq!(
        by_the_same_authors(&listed[0].1, "plugin.a", &listed),
        ["theme.b"]
    );
}

#[test]
fn sounds_are_listed_in_words() {
    for (name, title) in [
        ("call_ringing", "Call ringing"),
        ("message1", "Message 1"),
        ("deafen", "Deafen"),
        ("", ""),
    ] {
        assert_eq!(listing_page::sound_title(name), title);
    }
}

#[test]
fn an_installed_addon_leads_to_where_it_is_switched_on() {
    assert_eq!(listing_page::installed_route("plugin", "a.b"), "plugin:a.b");
    assert_eq!(
        listing_page::installed_route("bundle", "hear-ye"),
        "bundle:hear-ye"
    );
    assert_eq!(listing_page::installed_route("theme", "ember"), "design");
}

#[test]
fn bundles_and_what_they_hold_link_to_each_other() {
    let bundle = json!({ "includes": ["theme.a", "sound-pack.b", "theme.gone"] });
    let listed = [
        ("theme.a".to_owned(), json!({})),
        ("sound-pack.b".to_owned(), json!({})),
        ("theme.c".to_owned(), json!({})),
        ("bundle.a".to_owned(), bundle.clone()),
    ];

    assert_eq!(
        listing_page::linked(&bundle, "bundle.a", &listed),
        ["theme.a", "sound-pack.b"]
    );
    assert_eq!(
        listing_page::linked(&json!({}), "sound-pack.b", &listed),
        ["bundle.a"]
    );
    assert!(listing_page::linked(&json!({}), "theme.c", &listed).is_empty());
}

#[test]
fn many_very_good_ratings_stand_above_a_single_perfect_one() {
    let rating = |count, average| reviews::Rating { count, average };

    assert!(reviews::standing(rating(20, 4.8)) > reviews::standing(rating(1, 5.0)));
    assert!(reviews::standing(rating(1, 5.0)) > reviews::standing(rating(1, 2.0)));
}
