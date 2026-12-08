use astral_tools::watch::{Action, Device, actions, device_from, touched_files};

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
fn core_edits_deploy_to_the_chosen_device() {
    let core = files(&["packages/core/lua/enums.rs"]);
    assert_eq!(actions(&core, Device::Ios), [Action::Deploy(Device::Ios)]);
    assert_eq!(
        actions(&core, Device::Android),
        [Action::Deploy(Device::Android)]
    );
}

#[test]
fn other_platform_edits_do_not_deploy() {
    assert!(actions(&files(&["packages/android/native/src/lib.rs"]), Device::Ios).is_empty());
    assert!(actions(&files(&["packages/ios/tweak/hooks.m"]), Device::Android).is_empty());
}

#[test]
fn docs_tests_and_tools_do_nothing() {
    let planned = actions(
        &files(&[
            "packages/core/README.md",
            "packages/core/tests/lua.rs",
            "packages/tools/cli/lint.rs",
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
