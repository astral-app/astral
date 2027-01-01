use std::path::Path;

use astral_core::app::disk_use::{Owner, measure};
use astral_core::support::image_cache;

use crate::support;
use support::write;

fn addon(name: &str) -> Owner {
    Owner::Addon(name.to_owned())
}

fn bytes_in(folder: &Path) -> u64 {
    std::fs::read_dir(folder)
        .expect("a folder")
        .flatten()
        .map(|entry| {
            let metadata = entry.metadata().expect("a file");

            if metadata.is_dir() {
                bytes_in(&entry.path())
            } else {
                metadata.len()
            }
        })
        .sum()
}

#[test]
fn every_file_belongs_to_someone_and_the_sum_is_the_folder() {
    let root = support::work("space");
    write(&root.join("plugins/astral.a/main.lua"), "12345");
    write(&root.join("plugins/.astral.a.previous"), "123");
    write(&root.join("plugin-files/astral.a/notes.txt"), "1234567");
    write(&root.join("plugin-databases/astral.b.sqlite"), "12");
    write(&root.join("plugin-databases/astral.b.sqlite-wal"), "1");
    write(&root.join("themes/astral.c.toml"), "1234");
    write(&root.join("image-cache/picture"), "123456");
    write(&root.join("plugin-storage.sqlite"), "1234567890");
    write(&root.join("settings.toml"), "1");

    let mut used = measure(&root);
    assert_eq!(used.total, bytes_in(&root));
    assert_eq!(used.owners[&addon("astral.a")], 12);
    assert_eq!(used.owners[&addon("astral.b")], 3);
    assert_eq!(used.owners[&addon("astral.c")], 4);
    assert_eq!(used.owners[&Owner::Pictures], 6);
    assert_eq!(used.owners[&Owner::OlderVersions], 3);
    assert_eq!(used.owners[&Owner::Astral], 11);

    used.credit("astral.a", 8);
    used.credit("astral.b", 100);
    assert_eq!(used.owners.values().sum::<u64>(), used.total);
    assert_eq!(used.biggest_first()[0], (addon("astral.a"), 20));
}

#[test]
fn a_file_shared_with_the_store_counts_once() {
    let root = support::work("space-shared");
    write(&root.join("store/one"), "12345");
    std::fs::create_dir_all(root.join("plugins/astral.a")).expect("a folder");
    std::fs::hard_link(
        root.join("store/one"),
        root.join("plugins/astral.a/main.lua"),
    )
    .expect("a hard link");

    let used = measure(&root);
    assert_eq!(used.total, 5);
    assert_eq!(used.biggest_first(), [(addon("astral.a"), 5)]);
}

#[test]
fn clearing_pictures_leaves_everything_an_addon_kept() {
    let root = support::work("space-clear");
    image_cache::configure(&root.join("image-cache"));
    let picture = b"\x89PNG\r\n\x1a\nsome picture";
    assert!(image_cache::store("https://a.example/1.png", picture));
    assert!(image_cache::store("https://a.example/2.png", picture));
    assert!(image_cache::pin("astral.a", "https://a.example/2.png"));
    write(&root.join("plugin-storage.sqlite"), "saved");

    assert_eq!(image_cache::clear(), picture.len() as u64);
    assert!(!image_cache::contains("https://a.example/1.png"));
    assert!(image_cache::contains("https://a.example/2.png"));
    assert!(root.join("plugin-storage.sqlite").exists());
}

#[test]
fn the_general_row_opens_the_page() {
    let open = |route: &str, key: &str| {
        astral_core::settings::pages::action(route, key, std::sync::Arc::new(|| {}))
    };

    assert_eq!(open("general", "space").as_deref(), Some("space"));
    assert_eq!(
        open("space", "space-addon.astral.a").as_deref(),
        Some("plugin:astral.a")
    );
}
