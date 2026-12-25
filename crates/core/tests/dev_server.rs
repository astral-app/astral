use astral_core::app::dev_server::put_pack_file;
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
