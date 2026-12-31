use std::path::{Path, PathBuf};

use astral_launcher::{built_tool, digest, only_swaps, write_note};

fn repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("astral-launcher-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    for file in [
        ".cargo/config.toml",
        "Cargo.lock",
        "Cargo.toml",
        "crates/core/src/lib.rs",
        "crates/devices/src/vphone.rs",
        "crates/devices/tests/phone.rs",
        "crates/tools/cli/main.rs",
        "crates/start/src/repo.rs",
        "crates/tools-build/src/files.rs",
        "rust-toolchain.toml",
        "target/debug/astral",
    ] {
        write(&root, file, "one");
    }

    root
}

fn write(root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("file");
}

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

#[test]
fn only_a_swap_may_use_the_tool_built_before() {
    assert!(only_swaps(&words("vphone swap")));
    assert!(only_swaps(&words("avd swap")));

    for line in [
        "vphone deploy",
        "vphone",
        "swap",
        "avd logs",
        "studio swap",
        "no-such-command",
        "vphone swapped",
    ] {
        assert!(!only_swaps(&words(line)), "{line}");
    }

    assert!(!only_swaps(&[]));
}

#[test]
fn a_change_to_what_swap_is_made_of_builds_the_tool_again() {
    let root = repository("sources");
    let note = root.join("target/debug/astral-build-note");
    let tool = root.join("target/debug/astral");
    let before = digest(&root).expect("digest");
    write_note(&note, &tool, &before).expect("note");

    write(&root, "crates/core/src/lib.rs", "two");
    write(&root, "crates/devices/tests/phone.rs", "two");
    assert_eq!(
        built_tool(&note, &digest(&root).expect("digest")),
        Some(tool.clone())
    );

    for file in [
        "crates/devices/src/vphone.rs",
        "crates/devices/src/added.rs",
        "crates/tools/cli/main.rs",
        "crates/start/src/repo.rs",
        "crates/tools-build/src/files.rs",
        "Cargo.lock",
        "rust-toolchain.toml",
    ] {
        let earlier = digest(&root).expect("digest");
        write(&root, file, "two");
        let changed = digest(&root).expect("digest");

        assert_ne!(earlier, changed, "{file}");
        assert_eq!(built_tool(&note, &changed), None, "{file}");
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_tool_something_else_replaced_is_not_used() {
    let root = repository("replaced");
    let note = root.join("target/debug/astral-build-note");
    let tool = root.join("target/debug/astral");
    let sources = digest(&root).expect("digest");

    assert_eq!(built_tool(&note, &sources), None);
    write_note(&note, &tool, &sources).expect("note");
    assert_eq!(built_tool(&note, &sources), Some(tool.clone()));

    std::thread::sleep(std::time::Duration::from_millis(20));
    write(&root, "target/debug/astral", "another build");
    assert_eq!(built_tool(&note, &sources), None);

    std::fs::remove_file(&tool).expect("tool");
    assert_eq!(built_tool(&note, &sources), None);

    let _ = std::fs::remove_dir_all(&root);
}
