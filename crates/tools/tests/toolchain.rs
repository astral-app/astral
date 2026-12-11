use astral_tools::toolchain::{Toolchain, civil_date, missing_parts};

#[test]
fn civil_dates_follow_the_calendar() {
    assert_eq!(civil_date(0), "1970-01-01");
    assert_eq!(civil_date(20_798), "2026-12-11");
    assert_eq!(civil_date(11_016), "2000-02-29");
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
        "nightly-2000-01-01",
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
