use astral_tools_checks::old_paths::parse;

const LIST: &str = r#"
releases = 20

[[paths]]
file = "old.rs"
marker = "fn old"
since = "0.50.0"
reads = "The old one."

[[paths]]
file = "newer.rs"
marker = "fn newer"
since = "0.60.0"
reads = "The newer one."
"#;

#[test]
fn a_path_is_due_once_enough_releases_passed() {
    let old = parse(LIST).unwrap();
    let due = |version| {
        old.due(version)
            .iter()
            .map(|path| path.file.clone())
            .collect::<Vec<_>>()
    };

    assert!(due("0.69.3").is_empty());
    assert_eq!(due("0.70.0"), ["old.rs"]);
    assert_eq!(due("0.80.0"), ["old.rs", "newer.rs"]);
}

#[test]
fn an_entry_without_its_code_is_reported() {
    let stale = parse(LIST)
        .unwrap()
        .stale(|file| (file == "old.rs").then(|| "fn old() {}".to_owned()));

    assert_eq!(stale.len(), 1);
    assert!(stale[0].starts_with("newer.rs"));
}
