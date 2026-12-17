use std::collections::BTreeSet;

use astral_tools_checks::screen_text::{Pieces, TextPolicy, finds_word};

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_private_name_is_replaced_only_as_a_whole_word() {
    let pieces = Pieces::new(names(&["App"]), names(&["App Icon"]));

    assert_eq!(pieces.apply("text", "App Icon"), "App Icon");
    assert_eq!(pieces.apply("text", "Apparently"), "Apparently");
    assert!(!finds_word(
        &pieces.apply("text", "ask App about it"),
        "App"
    ));
    assert_eq!(pieces.apply("uri", "App"), "App");
}

#[test]
fn a_joined_label_is_allowed_when_each_part_is_discords() {
    let mut policy = TextPolicy::new(&BTreeSet::new(), Vec::new()).with_official([
        "Language".to_owned(),
        "English, US".to_owned(),
        "US".to_owned(),
    ]);

    assert!(policy.allowed("Language, US"));
    assert!(!policy.allowed("Language, Somebody"));
}

#[test]
fn a_message_made_of_discords_words_stays_private() {
    let mut policy = TextPolicy::new(&BTreeSet::new(), b"look for this setting here".to_vec())
        .with_official(["{count} Members".to_owned(), "Members — {count}".to_owned()]);

    assert!(!policy.allowed("look for this setting at 6 here"));
    assert!(policy.allowed("9 Members"));
    assert!(policy.allowed("Members — 2"));
    assert!(policy.allowed("July 13, 2026"));
    assert!(policy.allowed("5 years ago"));
}

#[test]
fn a_message_being_edited_is_replaced_in_the_composer() {
    let pieces = Pieces::new(names(&["meet me at six"]), names(&[]));

    for key in [
        "forceValue.text",
        "largeContent.title",
        "truncationLabel.text",
    ] {
        assert!(!finds_word(
            &pieces.apply(key, "meet me at six"),
            "meet me at six"
        ));
    }
}
