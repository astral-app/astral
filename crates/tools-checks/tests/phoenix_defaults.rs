#[test]
fn the_studio_phoenix_defaults_match_the_captured_screens() {
    let path = astral_tools_build::repo::path(&[
        "apps",
        "web",
        "src",
        "playground",
        "sim",
        "phoenix-defaults.json",
    ]);
    let current = std::fs::read_to_string(&path).unwrap_or_default();

    assert_eq!(
        current,
        astral_tools_checks::phoenix_defaults::generated().unwrap(),
        "run cargo astral studio defaults"
    );
}
