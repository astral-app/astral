use std::collections::BTreeSet;
use std::path::Path;

use astral_tools::pack_pictures::{Picture, from_store, pointed_to, read_list};
use astral_tools::website::{compiled_from, unlisted, without_release};

fn names(files: &[&str]) -> BTreeSet<String> {
    files.iter().map(|file| (*file).to_owned()).collect()
}

#[test]
fn the_compilers_list_keeps_only_sources_of_this_repository() {
    let listing = "/repo/target/wasm/a.wasm: /repo/crates/a/src/lib.rs /repo/crates/a/../b/x.toml /opt/registry/c.rs /repo/target/gen.rs\n";

    assert_eq!(
        compiled_from(Path::new("/repo"), listing),
        names(&["crates/a/src/lib.rs", "crates/b/x.toml"])
    );
}

#[test]
fn a_file_no_source_covers_is_reported() {
    let files = names(&["crates/a/src/lib.rs", "crates/ab/src/lib.rs", "Cargo.toml"]);

    assert_eq!(
        unlisted(&files, &names(&["crates/a", "Cargo.toml"])),
        ["crates/ab/src/lib.rs"]
    );
}

#[test]
fn a_release_leaves_the_simulators_sources_alone() {
    let lockfile = |astral: &str, serde: &str| {
        format!(
            "version = 4\n\n[[package]]\nname = \"astral-core\"\nversion = \"{astral}\"\n\n[[package]]\nname = \"serde\"\nversion = \"{serde}\"\nsource = \"registry\"\n"
        )
    };

    let manifest = |astral: &str, dependency: &str| {
        format!(
            "[package]\nname = \"astral-core\"\nversion = \"{astral}\"\n\n[dependencies.serde]\nversion = \"{dependency}\"\n"
        )
    };

    for text in [lockfile, manifest] {
        let before = without_release(&text("0.84.0", "0.84.1"), "0.84.0");

        assert_eq!(before, without_release(&text("0.84.1", "0.84.1"), "0.84.1"));
        assert_ne!(before, without_release(&text("0.84.1", "2.0.0"), "0.84.1"));
    }
}

#[test]
fn a_pointer_names_its_picture() {
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:abc123\nsize 4\n";

    assert_eq!(pointed_to(pointer), Some("abc123"));
    assert_eq!(pointed_to("GIF89a"), None);
    assert_eq!(
        read_list("abc catalog/a b.webp\n").into_iter().next(),
        Some(Picture {
            digest: "abc".to_owned(),
            path: "catalog/a b.webp".to_owned()
        })
    );
}

#[test]
fn github_pages_is_not_the_store() {
    assert!(from_store("HTTP/2 200 \r\ncf-ray: 1\r\n"));
    assert!(!from_store("HTTP/2 200 \r\nX-GitHub-Request-Id: 1\r\n"));
    assert!(!from_store("HTTP/2 404 \r\n"));
}
