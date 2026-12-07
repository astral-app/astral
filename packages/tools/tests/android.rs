#[test]
fn recognises_config_splits_by_name() {
    use astral_tools::android::is_config_split;
    assert!(is_config_split("config.arm64_v8a.apk"));
    assert!(!is_config_split("base.apk"));
}
