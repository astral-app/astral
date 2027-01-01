use astral_core::plugins::search_rank::{Entry, rank_with, word_score};

fn entry<'a>(name: &'a str, description: &'a str) -> Entry<'a> {
    Entry {
        name,
        id: "",
        description,
        authors: "",
        popularity: 0.0,
    }
}

fn no_embeddings(_: &[String]) -> Option<Vec<Vec<f32>>> {
    None
}

#[test]
fn word_score_skips_stop_words_and_matches_stems() {
    let blocking = entry("Enhanced Blocking", "Hide messages from blocked users");

    assert!((word_score("block the people", &blocking) - 0.5).abs() < f32::EPSILON);
    assert!((word_score("hiding messages", &blocking) - 1.0).abs() < f32::EPSILON);
    assert_eq!(word_score("the", &blocking), 0.0);
}

#[test]
fn substring_matches_rank_first_and_unrelated_entries_drop() {
    let entries = [
        entry("Message Logger", "Keeps deleted and edited messages"),
        entry("Clear URLs", "Removes tracking parameters from links"),
        entry("Logger Tools", "Developer logging"),
    ];

    assert_eq!(rank_with("logger", &entries, &no_embeddings), [0, 2]);
    assert_eq!(rank_with("remove tracking", &entries, &no_embeddings), [1]);
    assert_eq!(rank_with("  ", &entries, &no_embeddings), [0, 1, 2]);
}

#[test]
fn a_short_word_is_no_match_for_a_long_one_that_starts_with_it() {
    let status = entry("Better Status Indicators", "Shows who is not online");
    let notifier = entry("Relationship Notifier", "Tells you who removed you");
    let declutter = entry("Declutter", "Hides what you never use");
    let translate = entry("Translate", "Translates messages");

    assert_eq!(word_score("notification", &status), 0.0);
    assert_eq!(word_score("notification", &notifier), 1.0);
    assert_eq!(word_score("hidden", &declutter), 1.0);
    assert_eq!(word_score("translation", &translate), 1.0);
}

#[test]
fn similar_meaning_is_kept_without_shared_words() {
    let entries = [
        entry("YouTube Adblock", "Skips sponsored segments in embeds"),
        entry("Avatar Radius", "Rounds profile pictures"),
    ];

    let embed = |texts: &[String]| {
        Some(
            texts
                .iter()
                .map(|text| {
                    if text.contains("Adblock") || text.contains("ads") {
                        vec![1.0, 0.1]
                    } else {
                        vec![0.0, 1.0]
                    }
                })
                .collect(),
        )
    };

    assert_eq!(rank_with("hide ads", &entries, &embed), [0]);
}

#[test]
fn popular_well_rated_addons_rise_among_equal_matches() {
    use astral_core::plugins::search_rank::popularity;

    let mut quiet = entry("Translate Messages", "Translate any message");
    let mut loved = entry("Translate Text", "Translate any message");
    quiet.popularity = popularity(10, None);
    loved.popularity = popularity(20_000, Some((4.8, 120)));

    assert_eq!(
        rank_with("translate", &[quiet, loved], &no_embeddings),
        [1, 0]
    );
}

#[test]
fn popularity_never_brings_in_an_unrelated_addon() {
    use astral_core::plugins::search_rank::popularity;

    let mut famous = entry("Clear URLs", "Removes tracking parameters from links");
    famous.popularity = popularity(1_000_000, Some((5.0, 10_000)));
    let matching = entry("Message Logger", "Keeps deleted messages");

    assert_eq!(
        rank_with("logger", &[famous, matching], &no_embeddings),
        [1]
    );
}

#[test]
fn few_reviews_count_less_than_many() {
    use astral_core::plugins::search_rank::popularity;

    assert!(popularity(0, Some((5.0, 1))) < popularity(0, Some((4.7, 200))));
    assert!(popularity(0, None) < popularity(5_000, None));
    assert!(popularity(10_000_000, Some((5.0, 1_000_000))) <= 1.0);
}

#[test]
fn a_mistyped_word_finds_what_was_meant_and_a_right_one_is_left_alone() {
    let entries = [
        entry("Message Logger", "Keeps deleted and edited messages"),
        entry("Local Notifications", "Notifies you without a server"),
        entry("Translate", "Reads any language"),
    ];

    for (typed, found) in [
        ("mesage loger", 0),
        ("messagelogger", 0),
        ("notifcations", 1),
        ("notifciat", 1),
        ("tarnslate", 2),
        ("translate", 2),
    ] {
        assert_eq!(
            rank_with(typed, &entries, &no_embeddings).first(),
            Some(&found),
            "{typed}"
        );
    }

    for unrelated in ["cats", "xyz", "zzzzzzzz", "relate"] {
        assert!(
            rank_with(unrelated, &entries, &no_embeddings).is_empty(),
            "{unrelated}"
        );
    }
}
