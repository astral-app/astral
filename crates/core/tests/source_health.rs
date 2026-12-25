use astral_core::plugins::repositories::Repository;
use astral_core::plugins::source_health::{Health, failed, loaded};

use crate::support::work;

#[test]
fn a_source_is_reported_only_after_several_failures_in_a_row() {
    let root = work("source-health");
    loaded(&root, 1_700_000_000);

    for _ in 0..2 {
        failed(&root, "HTTP 404");
    }

    assert!(!Health::read(&root).stopped_working());
    failed(&root, "HTTP 404");
    let health = Health::read(&root);
    assert!(health.stopped_working());
    assert_eq!(health.loaded_at, 1_700_000_000);
    assert_eq!(health.reason, "HTTP 404");

    loaded(&root, 1_700_000_100);
    assert!(!Health::read(&root).stopped_working());
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn sources_that_share_a_key_keep_separate_saved_lists() {
    let source = |url: &str| Repository {
        url: url.to_owned(),
        key: "a key".to_owned(),
        name: String::new(),
    };

    assert_ne!(
        source("https://example.com/stable/index.toml").folder(),
        source("https://example.com/beta/index.toml").folder()
    );
}
