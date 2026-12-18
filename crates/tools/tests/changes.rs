use astral_tools::changes::{affected_packages, affected_test_packages};

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn core_change_reaches_its_dependents() {
    let packages = affected_packages(&files(&["crates/lua/src/enums.rs"]))
        .expect("metadata")
        .expect("scoped");

    for name in [
        "astral-core",
        "astral-tools",
        "astral-ios",
        "astral-android",
    ] {
        assert!(
            packages.iter().any(|package| package == name),
            "{name} missing"
        );
    }
}

#[test]
fn leaf_change_stays_local() {
    let packages = affected_packages(&files(&["crates/tools/cli/lint.rs"]))
        .expect("metadata")
        .expect("scoped");
    assert_eq!(packages, ["astral-tools"]);
}

#[test]
fn docs_change_skips_clippy() {
    let packages = affected_packages(&files(&["docs/plugins.md"]))
        .expect("metadata")
        .expect("scoped");
    assert!(packages.is_empty());
}

#[test]
fn workspace_files_widen_to_everything() {
    assert!(
        affected_packages(&files(&["Cargo.lock"]))
            .expect("metadata")
            .is_none()
    );
    assert!(
        affected_packages(&files(&[".cargo/config.toml"]))
            .expect("metadata")
            .is_none()
    );
}

#[test]
fn addon_change_runs_the_repository_tests() {
    let packages = affected_test_packages(&files(&["packages/addons/plugins/valid-user/main.lua"]))
        .expect("metadata")
        .expect("scoped");
    assert_eq!(packages, ["astral-tools"]);
}

#[test]
fn docs_change_skips_the_tests() {
    let packages = affected_test_packages(&files(&["docs/plugins.md", "README.md"]))
        .expect("metadata")
        .expect("scoped");
    assert!(packages.is_empty());
}

#[test]
fn studio_tests_wait_for_studio_changes() {
    let tested = |paths: &[&str]| {
        affected_test_packages(&files(paths))
            .expect("metadata")
            .expect("scoped")
    };

    assert!(!tested(&["crates/lua/src/enums.rs"]).contains(&"astral-studio".to_owned()));
    assert!(tested(&["crates/studio/src/lib.rs"]).contains(&"astral-studio".to_owned()));
}
