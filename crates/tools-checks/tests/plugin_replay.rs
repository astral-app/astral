use std::path::Path;

use astral_tools_checks::plugin_tests::load_replay;

#[test]
fn every_plugin_loads_under_the_replay_recorder() {
    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/plugins");
    let platform = astral_core::lua::platform_constants::current();
    let mut failures = Vec::new();
    let mut folders: Vec<_> = std::fs::read_dir(&plugins)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join("manifest.toml").is_file())
        .collect();
    folders.sort();

    for folder in &folders {
        let manifest: toml::Table =
            toml::from_str(&std::fs::read_to_string(folder.join("manifest.toml")).unwrap())
                .unwrap();
        let main = folder.join(
            manifest
                .get("main")
                .and_then(toml::Value::as_str)
                .unwrap_or("main.lua"),
        );

        if let Err(error) = load_replay(folder, &main, platform) {
            failures.push(format!(
                "{}: {error}",
                folder.file_name().unwrap().to_string_lossy()
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {} plugins:\n{}",
        failures.len(),
        folders.len(),
        failures.join("\n")
    );
}
