use astral_core::support::text_order::{compare, fold};

fn sorted(tag: &str, words: &[&str]) -> String {
    let mut words = words.to_vec();
    words.sort_by(|left, right| compare(tag, left, right));
    words.join(" ")
}

#[test]
fn folding_ignores_capitals_in_every_language() {
    assert_eq!(fold("École"), fold("ÉCOLE"));
    assert_eq!(fold("привет"), fold("ПРИВЕТ"));
    assert_eq!(fold("ΟΔΟΣ"), fold("οδος"));
    assert_eq!(fold("Straße"), fold("STRASSE"));
    assert_eq!(fold("Hello World"), "hello world");
    assert_ne!(fold("ecole"), fold("école"));
}

#[test]
fn folding_ignores_how_accents_are_stored() {
    assert_eq!(fold("E\u{301}cole"), fold("école"));
}

#[test]
fn words_sort_the_way_the_language_does() {
    let words = ["Zebra", "Äpfel", "ost", "apfel", "Öl"];
    assert_eq!(sorted("de", &words), "apfel Äpfel Öl ost Zebra");
    assert_eq!(sorted("sv", &words), "apfel ost Zebra Äpfel Öl");
}

#[test]
fn numbers_inside_names_sort_by_value() {
    assert_eq!(
        sorted("en", &["room10", "room2", "Room1"]),
        "Room1 room2 room10"
    );
}
