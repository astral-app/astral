use std::collections::{BTreeMap, BTreeSet};

use astral_core::settings::pages::following::{Listing, advance};
use astral_core::settings::pages::{action, model, newest_first};
use serde_json::{Value, json};

use crate::support::{self, changed, configure_pages, on_page, reset_pages};

const DAY: i64 = 24 * 60 * 60;

fn listing(id: &str, version: &str, author: &str) -> Listing {
    Listing {
        key: format!("plugin.{id}"),
        name: id.to_owned(),
        version: version.to_owned(),
        authors: vec![(author.to_owned(), author.to_owned())],
    }
}

fn following(authors: &[&str]) -> BTreeSet<String> {
    authors.iter().map(|author| (*author).to_owned()).collect()
}

#[test]
fn the_weekly_notice_names_new_addons_and_versions_of_followed_authors() {
    let followed = following(&["ada"]);
    let first = [
        listing("one", "1.0.0", "ada"),
        listing("two", "1.0.0", "bo"),
    ];
    let (stored, names) = advance(None, &first, &followed, 0);
    assert!(names.is_empty());

    let later = [
        listing("one", "1.1.0", "ada"),
        listing("two", "2.0.0", "bo"),
        listing("three", "0.1.0", "ada"),
    ];
    let (stored, names) = advance(Some(stored), &later, &followed, 6 * DAY);
    assert!(names.is_empty());

    let (stored, names) = advance(Some(stored), &later, &followed, 7 * DAY);
    assert_eq!(names, ["one", "three"]);

    let (_, names) = advance(Some(stored), &later, &followed, 14 * DAY);
    assert!(names.is_empty());
}

#[test]
fn a_newly_followed_author_starts_from_what_is_listed_now() {
    let listed = [
        listing("one", "1.0.0", "ada"),
        listing("two", "1.0.0", "bo"),
    ];
    let (stored, _) = advance(None, &listed, &following(&["ada"]), 0);
    let both = following(&["ada", "bo"]);
    let (stored, names) = advance(Some(stored), &listed, &both, DAY);
    assert!(names.is_empty());

    let (stored, names) = advance(Some(stored), &listed, &both, 7 * DAY);
    assert!(names.is_empty());

    let released = [
        listing("one", "1.0.0", "ada"),
        listing("two", "1.1.0", "bo"),
    ];
    let (_, names) = advance(Some(stored), &released, &following(&["ada"]), 14 * DAY);
    assert!(names.is_empty());
}

#[test]
fn the_marketplace_marks_what_was_listed_since_the_last_visit() {
    let root = support::work("following");
    let handle = support::settings(&root);
    on_page("catalog", |_, _| {
        json!({ "plugins": [
            { "id": "a.old", "name": "Old", "version": "1.0.0", "authors": [{ "id": "1", "name": "Ada" }] },
            { "id": "a.fresh", "name": "Fresh", "version": "1.0.0", "authors": [{ "id": "2", "name": "Bo" }] },
        ] })
    });
    on_page("plugins", |_, _| Value::Array(Vec::new()));
    configure_pages(handle, "0.0.1");
    support::set_setting(
        handle,
        "astral::marketplace",
        "seen",
        json!(["plugin.a.old"]),
    );

    for _ in 0..2 {
        let marked: Vec<String> = model("marketplace")
            .cards
            .iter()
            .filter(|card| !card.badge.is_empty())
            .map(|card| card.title.clone())
            .collect();
        assert_eq!(marked, ["Fresh"]);
    }

    assert_eq!(
        action("marketplace", "authors", changed()).as_deref(),
        Some("authors")
    );

    let buttons = || {
        model("authors").sections[1]
            .rows
            .iter()
            .filter_map(|row| row.button.as_ref().map(|button| button.key.clone()))
            .collect::<Vec<_>>()
    };

    assert_eq!(buttons(), ["follow-author.1", "follow-author.2"]);
    action("authors", "follow-author.2", changed());
    assert_eq!(buttons(), ["follow-author.2"]);
    reset_pages();
}

#[test]
fn newest_puts_the_latest_addons_first_and_dates_undated_ones_by_when_they_showed_up() {
    let mut listed = vec![
        json!({"id": "old", "added": 100, "updated": 900}),
        json!({"id": "foreign"}),
        json!({"id": "new", "added": 300, "updated": 300}),
        json!({"id": "old-too", "added": 100, "updated": 950}),
    ];
    let first_seen = BTreeMap::from([("plugin.foreign".to_owned(), 200)]);
    newest_first(&mut listed, &first_seen, "plugin");
    let order: Vec<&str> = listed
        .iter()
        .filter_map(|package| package["id"].as_str())
        .collect();

    assert_eq!(order, ["new", "foreign", "old-too", "old"]);
}
