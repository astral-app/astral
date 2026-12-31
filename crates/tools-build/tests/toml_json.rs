use astral_tools_build::toml_json::generated;

#[test]
fn committed_json_matches_its_toml_source() {
    let outputs = generated().expect("JSON generates");
    assert!(
        outputs.len() >= 4,
        "extension manifest, a locale and both VS Code files"
    );

    for (path, json) in outputs {
        let committed = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let committed: serde_json::Value = serde_json::from_str(&committed)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let expected: serde_json::Value =
            serde_json::from_str(&json).expect("generated JSON parses");
        assert_eq!(
            committed,
            expected,
            "{} is out of date; run whizzler astral format",
            path.display()
        );
    }
}
