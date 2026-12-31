use astral_pluto_vm::pattern::{examples, is_match};

fn checked(pattern: &str) -> (Vec<String>, Vec<String>) {
    let found = examples(pattern.as_bytes()).expect("a pattern");

    for text in &found.catches {
        assert!(
            is_match(text.as_bytes(), pattern.as_bytes()),
            "{pattern} misses {text}"
        );
    }

    for text in &found.misses {
        assert!(
            !is_match(text.as_bytes(), pattern.as_bytes()),
            "{pattern} catches {text}"
        );
    }

    (found.catches, found.misses)
}

#[test]
fn a_choice_of_letters_makes_the_words_it_was_written_for() {
    let (catches, misses) = checked("[as][lo][bn][ug]m?");
    assert!(catches.contains(&"albumm".to_owned()) || catches.contains(&"album".to_owned()));
    assert!(catches.contains(&"song".to_owned()), "{catches:?}");
    assert_eq!(misses.len(), 3);
}

#[test]
fn every_kind_of_item_gets_a_text() {
    for pattern in [
        "^%s*(.-)%s*$",
        "https?://[%w%.]+/(%d+)",
        "%f[%w]cat%f[%W]",
        "%b()",
        "(%a)%1",
        "^<@!?(%d+)>$",
        "()%.()",
        "[^%s]+@[^%s]+",
        "é+",
        "%d%d?:%d%d",
        "%%",
        "%$",
        "a$b",
        "[]]",
        "[%]]",
        "[^]]x",
        "[a-c]-z",
    ] {
        assert!(!checked(pattern).0.is_empty(), "{pattern}");
    }
}

#[test]
fn a_pattern_that_catches_everything_has_no_miss() {
    assert!(checked(".*").1.is_empty());
}

#[test]
fn impossible_and_broken_patterns_claim_nothing() {
    let (catches, misses) = checked("^a$b%f[x]y");
    assert!(catches.is_empty() && misses.is_empty(), "{catches:?}");
    assert!(examples(b"[a").is_err());
    assert!(examples(b"%1").is_err());
}
