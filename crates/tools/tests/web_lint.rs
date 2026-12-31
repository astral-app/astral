use astral_tools::oxc_programs::{OXFMT, OXLINT};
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

#[test]
fn both_oxc_programs_are_pinned_for_every_computer() {
    for host in [
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "aarch64-unknown-linux-musl",
        "x86_64-unknown-linux-musl",
    ] {
        for program in [OXLINT, OXFMT] {
            assert!(
                program
                    .digest(host)
                    .is_some_and(|digest| digest.len() == 64)
            );
        }
    }

    assert_eq!(
        OXFMT.url("aarch64-apple-darwin"),
        format!(
            "https://github.com/oxc-project/oxc/releases/download/oxfmt_v{}/oxfmt-aarch64-apple-darwin.tar.gz",
            OXFMT.version
        )
    );
}

#[test]
fn oxc_toml_renders_both_oxc_configs() {
    let source =
        std::fs::read_to_string(astral_tools::repo::path(&[astral_tools::web_lint::SOURCE]))
            .expect("oxc.toml");
    let (lint, format) = astral_tools::web_lint::configs(&source).expect("configs");
    let lint: serde_json::Value = serde_json::from_str(&lint).expect("lint json");
    let format: serde_json::Value = serde_json::from_str(&format).expect("format json");

    assert_eq!(
        lint["$schema"],
        "./node_modules/oxlint/configuration_schema.json"
    );
    assert_eq!(lint["extends"][0], format!("{SHARED_CONFIG}base.json"));
    assert_eq!(lint["rules"]["eqeqeq"], "error");
    assert_eq!(
        lint["overrides"][0]["rules"]["oxc-config/kebab-case-filename"],
        "off"
    );
    assert_eq!(
        lint["rules"]["typescript/no-misused-promises"],
        serde_json::json!(["error", { "checksVoidReturn": { "attributes": false } }])
    );
    assert!(lint.get("rule_options").is_none());
    assert_eq!(format["useTabs"], true);
    assert_eq!(format["printWidth"], 100);
}
