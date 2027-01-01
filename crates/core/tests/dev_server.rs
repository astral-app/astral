use astral_core::app::dev_server::{log_lines, put_pack_file, write_plugin};
use astral_core::app::host;
use serde_json::json;

use crate::support;

#[test]
fn an_edited_file_replaces_the_installed_packs_copy() {
    let state = support::work("dev-pack");
    let installed = state.join("bundles/astral.campfire");
    std::fs::create_dir_all(&installed).expect("an installed bundle");
    std::fs::write(installed.join("manifest.toml"), "id = \"astral.campfire\"").expect("saved");
    std::fs::write(installed.join("theme.toml"), "old").expect("saved");

    let edited =
        json!({"folder": "bundles", "id": "astral.campfire", "path": "theme.toml", "data": "bmV3"});
    assert_eq!(put_pack_file(&state, &edited).status, 200);
    assert_eq!(
        std::fs::read_to_string(installed.join("theme.toml")).expect("the theme"),
        "new"
    );

    let removed = json!({"folder": "bundles", "id": "astral.campfire", "path": "theme.toml"});
    assert_eq!(put_pack_file(&state, &removed).status, 200);
    assert!(!installed.join("theme.toml").exists());
}

#[test]
fn only_files_of_an_installed_pack_can_be_written() {
    let state = support::work("dev-pack-refused");

    let status = |folder: &str, id: &str, path: &str| {
        let body = json!({"folder": folder, "id": id, "path": path, "data": "bmV3"});
        put_pack_file(&state, &body).status
    };

    assert_eq!(status("bundles", "astral.missing", "theme.toml"), 404);
    assert_eq!(status("plugins", "astral.badges", "main.lua"), 400);
    assert_eq!(status("bundles", "../plugins", "main.lua"), 400);
    assert_eq!(
        status("bundles", "astral.campfire", "../settings.toml"),
        400
    );
}

const PUSHED: &str = "id = \"you.pushed\"\nmain = \"main.lua\"";

#[test]
fn a_push_removes_the_files_that_are_gone_and_leaves_others_alone() {
    let plugins = support::work("dev-push-removed");
    let first = json!({
        "manifest": PUSHED,
        "main": "return 1",
        "modules": {"lib/old.lua": "return 2", "lib/kept.lua": "return 3", "i18n/de.toml": ""},
        "assets": {"media/old.png": "bmV3"},
    });
    assert!(write_plugin(&plugins, &first).is_ok());
    let folder = plugins.join("you.pushed");
    std::fs::write(folder.join("notes.txt"), "mine").expect("saved");

    let second = json!({
        "manifest": PUSHED,
        "main": "return 1",
        "modules": {"lib/kept.lua": "return 3"},
        "assets": {},
    });
    assert!(write_plugin(&plugins, &second).is_ok());

    assert!(folder.join("main.lua").exists());
    assert!(folder.join("manifest.toml").exists());
    assert!(folder.join("lib/kept.lua").exists());
    assert!(folder.join("notes.txt").exists());
    assert!(!folder.join("lib/old.lua").exists());
    assert!(!folder.join("i18n").exists());
    assert!(!folder.join("media").exists());

    let only_main = json!({"manifest": PUSHED, "main": "return 4"});
    assert!(write_plugin(&plugins, &only_main).is_ok());
    assert!(folder.join("lib/kept.lua").exists());
}

#[test]
fn a_push_names_the_files_it_did_not_take() {
    let plugins = support::work("dev-push-skipped");
    let large = "AAAA".repeat((400 << 10) / 3);
    let push = json!({
        "manifest": PUSHED,
        "main": "",
        "modules": {"../outside.lua": ""},
        "assets": {"large.png": large, "small.png": "bmV3"},
    });

    let Ok(pushed) = write_plugin(&plugins, &push) else {
        panic!("the push was refused");
    };

    assert_eq!(
        pushed.skipped.keys().collect::<Vec<_>>(),
        ["../outside.lua", "large.png"]
    );
    assert!(pushed.skipped["large.png"].contains("384 KB"));
    assert!(plugins.join("you.pushed/small.png").exists());
}

#[test]
fn a_line_of_astrals_own_reaches_the_developer_log_once() {
    const LINE: &str = "a line only this test writes";
    host::log(LINE);

    let written = log_lines()
        .iter()
        .filter(|line| line.ends_with(LINE))
        .count();

    assert_eq!(written, 1);
}
