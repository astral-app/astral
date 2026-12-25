use astral_tools_checks::site_addons::remixes;

#[test]
fn a_remixed_plugin_brings_its_whole_manifest() {
    let remixes = remixes();
    let plugins: Vec<_> = remixes
        .as_object()
        .unwrap()
        .values()
        .filter(|remix| remix["kind"] == "plugin")
        .collect();

    assert!(!plugins.is_empty());
    assert!(
        plugins
            .iter()
            .all(|remix| remix["manifest"]["version"].is_string())
    );
    assert!(
        plugins
            .iter()
            .any(|remix| remix["manifest"]["network_hosts"].is_array())
    );
}
