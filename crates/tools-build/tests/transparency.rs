use astral_tools_build::transparency::{chained, entries, next, verify_chain, with_sequence};

const INDEX: &str = "[astral]\nversion = \"0.28.0\"\n\n[[plugins]]\nid = \"astral.example\"\n";

#[test]
fn the_sequence_lives_in_the_astral_section() {
    let stamped = with_sequence(INDEX, 3);
    assert_eq!(
        stamped,
        "[astral]\nversion = \"0.28.0\"\nsequence = 3\n\n[[plugins]]\nid = \"astral.example\"\n"
    );
    assert_eq!(
        with_sequence(&stamped, 4),
        stamped.replace("sequence = 3", "sequence = 4")
    );
}

#[test]
fn each_changed_catalog_extends_the_chain() {
    let (first, entry) = next(INDEX, &[]);
    let first_entry = entry.unwrap();
    assert_eq!(first_entry.sequence, 1);

    let (same, unchanged) = next(&first, std::slice::from_ref(&first_entry));
    assert_eq!(same, first);
    assert!(unchanged.is_none());

    let edited = first.replace("astral.example", "astral.other");
    let (second, entry) = next(&edited, std::slice::from_ref(&first_entry));
    let second_entry = entry.unwrap();
    assert!(second.contains("sequence = 2"));
    assert_eq!(
        second_entry.chain,
        chained(&first_entry.chain, &second_entry.digest)
    );

    let log = vec![first_entry.clone(), second_entry.clone()];
    assert!(verify_chain(&log).is_ok());

    let mut forked = log.clone();
    forked[1].digest = first_entry.digest.clone();
    assert!(verify_chain(&forked).is_err());
    assert!(verify_chain(&[second_entry]).is_err());
}

#[test]
fn malformed_lines_are_refused() {
    assert!(entries("1 abc").is_err());
    assert_eq!(entries("\n").unwrap(), []);
}
