use astral_core::settings::pages::{released_version, version_is_newer};

#[test]
fn releases_follow_semantic_version_precedence() {
    assert!(version_is_newer("0.2.0", "0.1.9"));
    assert!(version_is_newer("0.1.10", "0.1.9"));
    assert!(!version_is_newer("0.1.9", "0.1.10"));
    assert!(!version_is_newer("0.1.0", "0.1.0"));
}

#[test]
fn a_release_outranks_its_own_prereleases() {
    assert!(version_is_newer("0.1.0", "0.1.0-beta.3"));
    assert!(!version_is_newer("0.1.0-beta.3", "0.1.0"));
    assert!(version_is_newer("0.1.0-beta.10", "0.1.0-beta.9"));
    assert!(version_is_newer("0.1.0-beta.1", "0.1.0-alpha.20"));
}

#[test]
fn build_metadata_never_counts_as_newer() {
    assert!(!version_is_newer("0.1.0+g1234abc", "0.1.0+g9999fff"));
}

#[test]
fn unparsable_versions_fall_back_to_natural_order() {
    assert!(version_is_newer("2024.10", "2024.9"));
    assert!(version_is_newer("1", ""));
    assert!(!version_is_newer("", "1"));
}

#[test]
fn updates_wait_until_the_release_is_published() {
    assert_eq!(released_version("0.13.0", "0.12.0"), "0.12.0");
    assert_eq!(released_version("0.13.0", "0.13.0"), "0.13.0");
    assert_eq!(released_version("0.13.0", ""), "0.13.0");
    assert_eq!(released_version("0.13.0", "0.14.0"), "0.13.0");
}

#[test]
fn the_release_is_read_from_the_catalogs_site() {
    use astral_core::plugins::marketplace::release_url;
    assert_eq!(
        release_url("https://astral.llc/catalog/index.toml").as_deref(),
        Some("https://astral.llc/release.json")
    );
    assert_eq!(release_url("http://astral.llc/catalog/index.toml"), None);
    assert_eq!(release_url("file:///tmp/catalog/index.toml"), None);
}

#[test]
fn the_daily_track_never_offers_more_than_the_release() {
    use astral_core::settings::pages::update_track::daily_version;
    assert_eq!(daily_version("0.60.0", "0.50.0"), "0.50.0");
    assert_eq!(daily_version("0.60.0", "0.60.0"), "0.60.0");
    assert_eq!(daily_version("0.60.0", "0.61.0"), "0.60.0");
    assert_eq!(daily_version("0.60.0", ""), "0.60.0");
}

#[test]
fn the_published_versions_survive_a_restart() {
    use astral_core::plugins::marketplace::Published;
    let release = serde_json::json!({ "version": "0.60.0", "daily": "0.50.0" });
    let published = Published::from_release(&release).unwrap();
    assert_eq!(published.daily, "0.50.0");
    assert_eq!(
        Published::from_cache(&published.to_cache()),
        Some(published)
    );
    assert_eq!(Published::from_cache("0.60.0").unwrap().daily, "");
    assert_eq!(Published::from_cache(""), None);
    assert_eq!(Published::from_release(&serde_json::json!({})), None);
}
