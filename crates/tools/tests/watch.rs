use astral_tools::repo;
use astral_tools::watch::{Action, Device, device_from, native_folders, pass, touched_files};

fn actions(files: &[String], device: Device) -> Vec<Action> {
    let native = native_folders(&repo::path(&[]), device);
    astral_tools::watch::actions(files, device, &native)
}

fn files(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

#[test]
fn plugin_edits_push_their_folder_once() {
    let planned = actions(
        &files(&[
            "packages/addons/plugins/valid-user/main.lua",
            "packages/addons/plugins/valid-user/manifest.toml",
        ]),
        Device::Ios,
    );
    assert_eq!(
        planned,
        [Action::PushPlugin(
            "packages/addons/plugins/valid-user".into()
        )]
    );
}

#[test]
fn plugin_tests_push_nothing() {
    let planned = actions(
        &files(&["packages/addons/plugins/valid-user/tests/main_test.lua"]),
        Device::Ios,
    );
    assert!(planned.is_empty());
}

#[test]
fn every_crate_the_app_is_built_from_swaps_the_library() {
    for folder in ["lua", "pluto-vm", "markdown", "search-rank", "addon-rules"] {
        let edited = files(&[&format!("crates/{folder}/src/lib.rs")]);

        assert_eq!(actions(&edited, Device::Ios), [Action::Swap(Device::Ios)]);
        assert_eq!(
            actions(&edited, Device::Android),
            [Action::Swap(Device::Android)]
        );
    }
}

#[test]
fn a_theme_edit_deploys_even_beside_a_code_edit() {
    let edited = files(&[
        "crates/lua/src/lib.rs",
        "packages/addons/themes/amoled/theme.toml",
    ]);

    assert_eq!(actions(&edited, Device::Ios), [Action::Deploy(Device::Ios)]);
}

#[test]
fn other_platform_edits_do_nothing() {
    assert!(actions(&files(&["apps/android/native/src/lib.rs"]), Device::Ios).is_empty());
    assert!(actions(&files(&["apps/ios/tweak/hooks.m"]), Device::Android).is_empty());
}

#[test]
fn docs_tests_and_tools_do_nothing() {
    let planned = actions(
        &files(&[
            "crates/core/README.md",
            "crates/core/tests/lua.rs",
            "crates/tools/cli/lint.rs",
            "docs/plugins.md",
        ]),
        Device::Ios,
    );
    assert!(planned.is_empty());
}

#[test]
fn device_follows_the_device_variable() {
    assert_eq!(device_from("android"), Device::Android);
    assert_eq!(device_from("android:emulator-5554"), Device::Android);
    assert_eq!(device_from(""), Device::Ios);
    assert_eq!(device_from("00008030-001234"), Device::Ios);
}

#[test]
fn restored_files_count_as_touched() {
    use std::collections::BTreeMap;
    use std::time::{Duration, SystemTime};
    let early = SystemTime::UNIX_EPOCH;
    let late = early + Duration::from_secs(5);
    let seen = BTreeMap::from([("a.lua".to_owned(), early), ("b.lua".to_owned(), early)]);
    let current = BTreeMap::from([("a.lua".to_owned(), late), ("c.lua".to_owned(), late)]);
    let mut touched = touched_files(&seen, &current);
    touched.sort();
    assert_eq!(touched, ["a.lua", "b.lua", "c.lua"]);
}

#[test]
fn a_built_in_addon_is_compiled_before_the_library_is_swapped() {
    let edited = files(&[
        "packages/addons/internal/badges/main.lua",
        "packages/addons/internal/badges/main.luac",
        "packages/addons/internal/arrange/tests/arrange-test.lua",
    ]);

    assert_eq!(
        actions(&edited, Device::Ios),
        [
            Action::CompileBuiltIn("packages/addons/internal/badges".into()),
            Action::Swap(Device::Ios)
        ]
    );
}

#[test]
fn a_compiled_built_in_addon_starts_nothing_by_itself() {
    let compiled = files(&["packages/addons/internal/badges/main.luac"]);

    assert!(actions(&compiled, Device::Ios).is_empty());
}

#[test]
fn the_shared_lua_library_swaps_the_library_it_is_embedded_in() {
    let edited = files(&["packages/sdk/library/astral.lua"]);

    assert_eq!(
        actions(&edited, Device::Android),
        [Action::Swap(Device::Android)]
    );
}

#[test]
fn edited_files_of_packs_and_bundles_are_pushed_together() {
    let bundle = "packages/addons/bundles/campfire/theme.toml";
    let icon = "packages/addons/icon-packs/liquid-glass/icons/ic_pin.png";
    let signature = "packages/addons/bundles/campfire/signature";

    assert_eq!(
        actions(&files(&[bundle, icon, signature]), Device::Ios),
        [Action::PushPackFiles(files(&[bundle, icon]))]
    );
}

fn git(root: &std::path::Path, arguments: &[&str]) {
    let status = std::process::Command::new("git")
        .current_dir(root)
        .args(arguments)
        .status()
        .expect("git runs");
    assert!(status.success());
}

#[test]
fn a_file_saved_during_an_action_is_acted_on_in_the_next_pass() {
    let folder = repo::scratch().expect("a folder");
    let root = &folder.0;
    let source = root.join("state.rs");
    git(root, &["init", "--quiet"]);

    std::fs::write(&source, "first").expect("saved");
    let mut handled = Vec::new();
    let seen = pass(root, &Default::default(), &|| {}, &mut |touched| {
        handled.push(touched.to_vec());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&source, "second").expect("saved");
    });
    let seen = pass(root, &seen, &|| {}, &mut |touched| {
        handled.push(touched.to_vec())
    });
    pass(root, &seen, &|| {}, &mut |touched| {
        handled.push(touched.to_vec())
    });

    assert_eq!(handled, [files(&["state.rs"]), files(&["state.rs"])]);
}
