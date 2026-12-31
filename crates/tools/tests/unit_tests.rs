use astral_tools::unit_tests::{check_all, findings, untested_folders};

#[test]
fn a_target_without_tests_names_its_source_folder() {
    let folders =
        |manifest: &str| untested_folders(manifest).unwrap_or_else(|error| panic!("{error}"));

    assert_eq!(folders("[lib]\ntest = false\n"), ["src/"]);
    assert_eq!(
        folders(
            "[lib]\npath = \"cli/lib.rs\"\n\n[[bin]]\nname = \"astral\"\npath = \"cli/main.rs\"\ntest = false\n"
        ),
        ["cli/"]
    );
    assert!(folders("[lib]\ntest = true\n").is_empty());
    assert!(folders("[package]\nname = \"a\"\n").is_empty());
}

#[test]
fn no_unit_test_hides_in_a_crate_that_skips_them() {
    let source = "mod tests {\n    #[test]\n    fn adds() {}\n}\n";

    assert_eq!(findings(source), [2]);
    assert_eq!(check_all(), Ok(()));
}
