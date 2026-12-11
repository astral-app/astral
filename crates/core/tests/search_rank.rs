use astral_core::plugins::search_rank::{Entry, rank_with, word_score};

fn entry<'a>(name: &'a str, description: &'a str) -> Entry<'a> {
    Entry {
        name,
        id: "",
        description,
        authors: "",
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
