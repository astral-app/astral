use astral_tools::web_lint::{SHARED_CONFIG, VENDORED_CONFIG, VENDORED_FILES, effective_config};

#[test]
fn the_vendored_shared_config_matches_the_installed_package() {
    let root = astral_tools::repo::path(&[]);
    let installed = root.join(SHARED_CONFIG);

    if !installed.is_dir() {
        return;
    }

    for file in VENDORED_FILES {
        let vendored =
            std::fs::read_to_string(root.join(VENDORED_CONFIG).join(file)).expect("vendored");
        let package = std::fs::read_to_string(installed.join(file)).expect("package");
        assert_eq!(
            vendored, package,
            "{file} differs; copy it from {SHARED_CONFIG}"
        );
    }
}

#[test]
fn extends_falls_back_to_the_vendored_copy_without_node_modules() {
    let config = format!(r#"{{"extends": ["{SHARED_CONFIG}base.json"]}}"#);
    let empty = std::env::temp_dir().join(format!("astral-web-lint-{}", std::process::id()));
    std::fs::create_dir_all(&empty).expect("directory");

    assert_eq!(
        effective_config(&config, &empty),
        format!(r#"{{"extends": ["./{VENDORED_CONFIG}base.json"]}}"#)
    );
    let installed = empty.join(SHARED_CONFIG);
    std::fs::create_dir_all(&installed).expect("installed package");
    std::fs::write(installed.join(VENDORED_FILES[0]), "{}").expect("installed config");
    assert_eq!(effective_config(&config, &empty), config);
    let _ = std::fs::remove_dir_all(&empty);
}
