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
    let mut policy = TextPolicy::new(BTreeSet::new(), Vec::new()).with_official([
        "Language".to_owned(),
        "English, US".to_owned(),
        "US".to_owned(),
    ]);

    assert!(policy.allowed("Language, US"));
    assert!(!policy.allowed("Language, Somebody"));
}
