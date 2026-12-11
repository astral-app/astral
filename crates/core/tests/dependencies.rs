use astral_core::lua::plugins::dependency::Dependency;
use astral_core::plugins::marketplace::{dependencies, resolve, unmet};
use serde_json::json;

#[test]
fn ranges_pick_compatible_library_versions() {
    let package = json!({"depends": ["astral.any", {"id": "astral.lib", "version": "^1.2"}, {"id": "astral.bad", "version": "not a range"}]});
    let listed = dependencies(&package);
    assert_eq!(listed.len(), 2);
    let (any, library) = (&listed[0], &listed[1]);

    assert!(!unmet(any, Some("0.0.1")));
    assert!(unmet(any, None));
    assert!(!unmet(library, Some("1.4.0")));
    assert!(unmet(library, Some("1.1.9")));
    assert!(unmet(library, Some("2.0.0")));

    assert!(
        resolve(
            library,
            Some(json!({"id": "astral.lib", "version": "1.3.0"}))
        )
        .is_ok()
    );
    let too_new = resolve(
        library,
        Some(json!({"id": "astral.lib", "version": "2.0.0"})),
    );
    assert_eq!(
        too_new.err().as_deref(),
        Some("needs astral.lib ^1.2, but the catalog has 2.0.0")
    );
    assert!(resolve(library, None).is_err());
}

#[test]
fn manifest_tables_parse_like_catalog_entries() {
    let manifest: toml::Value = toml::from_str(
        "depends = [\"astral.any\", { id = \"astral.lib\", version = \">=1.0, <3\" }]",
    )
    .expect("manifest");
    let parsed: Vec<Dependency> = manifest["depends"]
        .as_array()
        .expect("depends")
        .iter()
        .filter_map(Dependency::from_toml)
        .collect();

    assert_eq!(parsed[0].describe(), "astral.any");
    assert_eq!(parsed[1].describe(), "astral.lib >=1.0, <3");
    assert!(parsed[1].accepts("2.9.0"));
}
