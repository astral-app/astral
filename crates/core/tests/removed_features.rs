use astral_core::app::removed_features::{MANIFEST, message, title};
use astral_core::support::translations::choose;

fn missing(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_removed_features_are_named_in_the_chosen_language() {
    choose(&["de".to_owned()]);
    let shown = message(&missing(&["Share.appex", "Other.appex"]));

    assert_eq!(
        title(),
        "Dein Installationsprogramm hat Funktionen entfernt"
    );
    assert!(
        shown.contains("\n\nAus anderen Apps in Discord teilen\nOther\n\n"),
        "{shown}"
    );

    choose(&["en-GB".to_owned()]);
    let shown = message(&missing(&["OpenInAstral.appex"]));

    assert_eq!(title(), "Your installer removed some features");
    assert!(
        shown.contains("\n\nOpening Discord links from Safari\n\n"),
        "{shown}"
    );
}

#[test]
fn an_unreadable_list_names_no_feature() {
    choose(&["en-US".to_owned()]);
    let shown = message(&missing(&[MANIFEST]));

    assert!(shown.contains("can't be read"), "{shown}");
}
