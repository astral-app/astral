use astral_tools::check;

fn planned(path: &str, exists: bool) -> String {
    let rules = check::rules();

    check::plan(&rules, &[path.to_owned()], |_| exists)
        .iter()
        .map(|(rule, _)| rule.name)
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
fn picks_affected_steps() {
    for (path, want) in [
        (
            "crates/lua/src/host/mod.rs",
            "rust,rust magic numbers,rust padding lines,typos,lua tests",
        ),
        (
            "crates/tools/cli/check.rs",
            "rust,rust magic numbers,rust padding lines,typos",
        ),
        ("apps/ios/sources/Themes.mm", "objc boolean boxing,typos"),
        ("README.md", "typos"),
    ] {
        assert_eq!(planned(path, true), want, "{path}");
    }
}

#[test]
fn skips_file_scoped_steps_for_deletions() {
    assert_eq!(planned("crates/lua/src/pluto/removed.cpp", false), "");
}
