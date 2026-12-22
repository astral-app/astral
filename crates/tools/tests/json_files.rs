use astral_tools::json_files::{check, problems, tracked_files};

#[test]
fn repository_json_is_all_allowed() {
    check(&tracked_files().expect("tracked")).expect("allowed");
}

#[test]
fn new_json_data_is_refused() {
    let files = [
        "packages/addons/plugins/x/settings.json".to_owned(),
        "apps/web/package.json".to_owned(),
        "vendor/third-party/.cargo_vcs_info.json".to_owned(),
    ];

    assert_eq!(problems(&files).len(), 1);
}
