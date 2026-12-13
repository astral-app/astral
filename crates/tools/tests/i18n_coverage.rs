use std::collections::BTreeMap;

use astral_tools::i18n::{borrowed, coverage_percent};

fn messages(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
        .collect()
}

#[test]
fn coverage_counts_english_keys_a_locale_translates() {
    let english = messages(&[("A", "One"), ("B", "Two"), ("C", "Three"), ("D", "Four")]);
    let german = messages(&[("A", "Eins"), ("C", "Drei")]);

    assert_eq!(coverage_percent(&english, &german), 50);
    assert_eq!(coverage_percent(&BTreeMap::new(), &german), 100);
}

#[test]
fn borrowing_takes_discords_translation_of_the_same_english_wording() {
    let english = messages(&[
        ("ASTRAL_UPDATE", "Update"),
        ("ASTRAL_DONE", "Done"),
        ("ASTRAL_OWN", "Mine"),
    ]);
    let current = messages(&[("ASTRAL_DONE", "Fertig")]);
    let discord_english = messages(&[("UPDATE", "Update"), ("DONE", "Done")]);
    let discord_german = messages(&[("UPDATE", "Aktualisieren"), ("DONE", "Erledigt")]);

    assert_eq!(
        borrowed(&english, &current, &discord_english, &discord_german),
        messages(&[("ASTRAL_UPDATE", "Aktualisieren")])
    );
}
