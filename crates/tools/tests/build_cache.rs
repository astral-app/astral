use astral_tools::repo::cache_prefix;

#[test]
fn compilers_run_directly_without_the_build_cache() {
    assert_eq!(cache_prefix("c++", false), None);
    assert_eq!(cache_prefix("cargo", false), None);
}

#[test]
fn only_builds_go_through_the_build_cache() {
    assert_eq!(cache_prefix("c++", true), Some(["exec"].as_slice()));
    assert_eq!(cache_prefix("cargo", true), Some([].as_slice()));
    assert_eq!(cache_prefix("git", true), None);
}
