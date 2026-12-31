use astral_tools::repo;
use astral_tools::toolchain::{Toolchain, candidates, missing_parts, supported_toolchains};

const OLD: &str = "nightly-2000-01-01";
const MIDDLE: &str = "nightly-2000-02-01";
const NEW: &str = "nightly-2000-03-01";

fn supported() -> Vec<String> {
    repo::strings(&["1.99.1", OLD, NEW, MIDDLE])
}

#[test]
fn a_bump_tries_newer_supported_nightlies_newest_first() {
    assert_eq!(
        candidates(&supported(), OLD, None),
        Ok(repo::strings(&[NEW, MIDDLE]))
    );
    assert_eq!(candidates(&supported(), NEW, None), Ok(Vec::new()));
}

#[test]
fn a_bump_leaves_an_unsupported_nightly() {
    assert_eq!(
        candidates(&supported(), "nightly-2000-04-01", None),
        Ok(repo::strings(&[NEW, MIDDLE, OLD]))
    );
}

#[test]
fn a_bump_refuses_a_date_whizzler_does_not_support() {
    assert_eq!(
        candidates(&supported(), OLD, Some("2000-02-01")),
        Ok(repo::strings(&[MIDDLE]))
    );
    assert!(candidates(&supported(), OLD, Some("2000-02-02")).is_err());
}

#[test]
fn whizzler_supports_the_pinned_toolchain() {
    let pinned = repo::toolchain().expect("pinned toolchain");
    let supported = supported_toolchains().expect("supported toolchains");

    assert!(supported.contains(&pinned), "Whizzler cannot use {pinned}");
}

#[test]
fn a_nightly_missing_a_component_or_target_is_refused() {
    let manifest: toml::Value = toml::from_str(
        r#"
[renames.clippy]
to = "clippy-preview"

[pkg.clippy-preview.target.x86_64-unknown-linux-gnu]
available = true

[pkg.clippy-preview.target.aarch64-apple-darwin]
available = true

[pkg.miri-preview.target.x86_64-unknown-linux-gnu]
available = true

[pkg.miri-preview.target.aarch64-apple-darwin]
available = false

[pkg.rust-src.target."*"]
available = true

[pkg.rust-std.target.aarch64-linux-android]
available = true

[renames.miri]
to = "miri-preview"
"#,
    )
    .expect("fixture parses");
    let toolchain = Toolchain::new(
        OLD,
        &["clippy", "rust-src"],
        &["aarch64-linux-android", "aarch64-apple-ios"],
    );

    assert_eq!(
        missing_parts(&manifest, &toolchain),
        vec![
            "miri on aarch64-apple-darwin".to_owned(),
            "rust-std for aarch64-apple-ios".to_owned()
        ]
    );
}

#[test]
fn no_workflow_names_a_dated_nightly() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/*.yml");
    let workflows = astral_tools::files::glob(&folder);
    assert!(!workflows.is_empty());

    for workflow in workflows {
        let text = std::fs::read_to_string(&workflow).expect("workflow");
        assert!(
            !text.contains("nightly-20"),
            "{} names a nightly; the weekly toolchain bump may not change workflows, so read it from rust-toolchain.toml",
            workflow.display()
        );
    }
}
