use astral_tools_build::repo::RELEASE_FLAGS;

#[test]
fn release_builds_keep_debug_formatting_because_ureq_writes_the_http_version_with_it() {
    assert!(!RELEASE_FLAGS.contains("fmt-debug"));
}
