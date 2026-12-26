use std::collections::{BTreeMap, BTreeSet};

use astral_tools::plugin_traces::{Observed, leftovers, reworded, word_problems};

fn seen(did: &[(&str, &str)], lines: &[&str]) -> Observed {
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for (owner, what) in did {
        found
            .entry((*owner).to_owned())
            .or_default()
            .insert((*what).to_owned());
    }

    Observed {
        did: found,
        screens: BTreeMap::from([(
            "chat".to_owned(),
            lines.iter().map(|line| (*line).to_owned()).collect(),
        )]),
    }
}

#[test]
fn an_addon_that_acts_only_on_english_words_is_named() {
    let english = seen(
        &[("one", "chat: insert on 1"), ("two", "chat: insert on 2")],
        &[],
    );
    let other = seen(&[("two", "chat: insert on 2")], &[]);

    assert_eq!(
        word_problems(&english, &other),
        ["one only with English words: chat: insert on 1"]
    );
    assert!(word_problems(&english, &english).is_empty());
}

#[test]
fn what_an_addon_leaves_or_takes_away_is_found() {
    let bare = seen(&[], &["0 view", "1 text", "1 text"]);
    let off = seen(&[], &["0 view", "1 text", "1 badge"]);

    assert_eq!(
        leftovers(&bare, &off),
        [
            ("chat".to_owned(), "+1 1 badge".to_owned()),
            ("chat".to_owned(), "-1 1 text".to_owned()),
        ]
    );
    assert!(leftovers(&bare, &bare).is_empty());
}

#[test]
fn only_words_people_read_are_changed() {
    assert_ne!(reworded("text", "Settings").as_deref(), Some("Settings"));
    assert!(reworded("text", "Settings").is_some());
    assert!(reworded("text", "42").is_none());
    assert!(reworded("accessibilityId", "chat").is_none());
}
