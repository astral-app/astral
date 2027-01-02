use std::path::{Path, PathBuf};

use astral_core::plugins::rollback::{
    expect_flush, finish_replacements, flush_installed, forget, previous_path,
    replace_keeping_previous, roll_back, settle, undone_version,
};

fn scratch(name: &str) -> PathBuf {
    let state = std::env::temp_dir().join(format!("astral-rollback-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&state);
    let root = state.join("plugins");
    std::fs::create_dir_all(&root).unwrap();

    root
}

fn clean(root: &Path) {
    std::fs::remove_dir_all(root.parent().unwrap()).unwrap();
}

fn stage(root: &Path, identifier: &str, version: &str) -> PathBuf {
    let staging = root.join(format!(".{identifier}.installing"));
    std::fs::create_dir_all(staging.join("lib")).unwrap();
    std::fs::write(
        staging.join("manifest.toml"),
        format!("id = \"{identifier}\"\nversion = \"{version}\"\n"),
    )
    .unwrap();
    std::fs::write(staging.join("lib").join("shared.lua"), "return 1").unwrap();

    staging
}

fn version(root: &Path, identifier: &str) -> String {
    astral_core::plugins::rollback::installed_version(&root.join(identifier)).unwrap()
}

#[test]
fn rolling_back_restores_the_version_from_before_the_last_healthy_launch() {
    let root = scratch("restore");
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "1")).unwrap();
    settle(&root);
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "2")).unwrap();
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "3")).unwrap();
    assert_eq!(version(&root, "app.example"), "3");
    assert_eq!(roll_back(&root), vec!["app.example".to_owned()]);
    assert_eq!(version(&root, "app.example"), "1");
    assert!(!previous_path(&root, "app.example").exists());
    clean(&root);
}

#[test]
fn an_undone_version_is_remembered_until_an_update_proves_healthy() {
    let root = scratch("undone");

    let install = |version: &str| {
        replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", version))
            .unwrap();
    };

    let undone = || undone_version(&root, "app.example");

    install("1");
    settle(&root);
    assert_eq!(undone(), None);
    install("2");
    roll_back(&root);
    assert_eq!(undone().as_deref(), Some("2"));
    settle(&root);
    assert_eq!(undone().as_deref(), Some("2"));
    install("3");
    roll_back(&root);
    assert_eq!(undone().as_deref(), Some("3"));
    install("4");
    settle(&root);
    assert_eq!(undone(), None);
    install("5");
    roll_back(&root);
    forget(&root, "app.example");
    assert_eq!(undone(), None);
    clean(&root);
}

#[test]
fn a_healthy_launch_drops_the_kept_versions() {
    let root = scratch("settle");
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "1")).unwrap();
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "2")).unwrap();
    settle(&root);
    assert!(roll_back(&root).is_empty());
    assert_eq!(version(&root, "app.example"), "2");
    clean(&root);
}

#[test]
fn fresh_installs_and_uninstalled_plugins_are_not_resurrected() {
    let root = scratch("forget");
    replace_keeping_previous(&root, "app.fresh", &stage(&root, "app.fresh", "1")).unwrap();
    replace_keeping_previous(&root, "app.gone", &stage(&root, "app.gone", "1")).unwrap();
    settle(&root);
    replace_keeping_previous(&root, "app.gone", &stage(&root, "app.gone", "2")).unwrap();
    std::fs::remove_dir_all(root.join("app.gone")).unwrap();
    forget(&root, "app.gone");
    assert!(roll_back(&root).is_empty());
    assert_eq!(version(&root, "app.fresh"), "1");
    assert!(!root.join("app.gone").exists());
    clean(&root);
}

#[test]
fn versions_share_unchanged_files_through_the_store() {
    use std::os::unix::fs::MetadataExt;

    let root = scratch("share");
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "1")).unwrap();
    let first = std::fs::metadata(root.join("app.example/lib/shared.lua"))
        .unwrap()
        .ino();
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "2")).unwrap();
    let second = std::fs::metadata(root.join("app.example/lib/shared.lua"))
        .unwrap()
        .ino();
    let store = astral_core::plugins::store::root_beside(&root);
    assert_eq!(first, second);
    assert_eq!(
        astral_core::plugins::store::versions(&store, "app.example").len(),
        2
    );
    assert_eq!(roll_back(&root), vec!["app.example".to_owned()]);
    assert_eq!(version(&root, "app.example"), "1");
    assert_eq!(
        std::fs::read_to_string(root.join("app.example/lib/shared.lua")).unwrap(),
        "return 1"
    );
    clean(&root);
}

#[test]
fn staged_files_already_linked_to_the_store_leave_no_temporary_links() {
    let root = scratch("prelinked");
    let store = astral_core::plugins::store::root_beside(&root);
    let staging = stage(&root, "app.example", "1");
    let shared = staging.join("lib").join("shared.lua");
    let digest = astral_core::plugins::store::put(&store, b"return 1").unwrap();
    assert!(astral_core::plugins::store::link_into(
        &store, &digest, &shared
    ));
    replace_keeping_previous(&root, "app.example", &staging).unwrap();
    let leftovers: Vec<String> = std::fs::read_dir(root.join("app.example/lib"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != "shared.lua")
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    clean(&root);
}

#[test]
fn a_corrupt_object_is_dropped_instead_of_restored() {
    let root = scratch("corrupt");
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "1")).unwrap();
    let store = astral_core::plugins::store::root_beside(&root);
    let files = astral_core::plugins::store::manifest(&store, "app.example", "1").unwrap();
    let digest = &files["lib/shared.lua"];
    std::fs::remove_dir_all(root.join("app.example")).unwrap();
    std::fs::write(
        astral_core::plugins::store::object_path(&store, digest),
        "tampered",
    )
    .unwrap();
    assert!(!astral_core::plugins::store::has(&store, digest));
    assert!(
        astral_core::plugins::store::materialize(
            &store,
            "app.example",
            "1",
            &root.join("app.example")
        )
        .is_err()
    );
    clean(&root);
}

#[test]
fn an_update_cut_off_halfway_keeps_a_complete_version() {
    let root = scratch("cut-off");
    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "1")).unwrap();
    let away = root.join(".app.example.replaced");

    std::fs::rename(root.join("app.example"), &away).unwrap();
    finish_replacements(&root);
    assert_eq!(version(&root, "app.example"), "1");

    replace_keeping_previous(&root, "app.example", &stage(&root, "app.example", "2")).unwrap();
    std::fs::create_dir_all(&away).unwrap();
    finish_replacements(&root);
    assert_eq!(version(&root, "app.example"), "2");
    assert!(!away.exists());
    clean(&root);
}

#[test]
fn a_start_drops_a_new_addon_whose_files_never_reached_the_disk() {
    let root = scratch("unflushed");
    let folder = root.join("app.example");
    let marker = root.join(".app.example.unflushed");
    let write = |main: &str| {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("main.lua"), main).unwrap();
        let digest =
            astral_core::support::crypto::hex(&astral_core::support::crypto::sha256(b"return {}"));
        std::fs::write(
            folder.join("signature"),
            format!("[files]\n\"main.lua\" = \"{digest}\"\n"),
        )
        .unwrap();
        assert!(expect_flush(&root, "app.example"));
    };

    write("return {}");
    finish_replacements(&root);
    assert!(folder.exists());
    assert!(!marker.exists());

    write("");
    finish_replacements(&root);
    assert!(!folder.exists());
    assert!(!marker.exists());

    write("return {}");
    flush_installed(&root, "app.example");
    assert!(!marker.exists());
    clean(&root);
}
