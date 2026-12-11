use std::cell::Cell;

use astral_core::plugins::signature_cache::{forget_all, verified};

use crate::support;

fn checks(key: &[u8], folder: &str, outcome: bool, count: &Cell<u32>) -> bool {
    verified(key, folder, "main.lua", || {
        count.set(count.get() + 1);
        outcome
    })
}

#[test]
fn verified_packages_skip_the_check_until_a_file_changes() {
    forget_all();
    let directory = support::work("signature-cache");
    std::fs::write(directory.join("main.lua"), "return 1").expect("main");
    std::fs::write(directory.join("signature"), "signed").expect("signature");
    let folder = directory.to_string_lossy().into_owned();
    let count = Cell::new(0);

    assert!(!checks(b"key", &folder, false, &count));
    assert!(!checks(b"key", &folder, false, &count));
    assert_eq!(count.get(), 2);

    assert!(checks(b"key", &folder, true, &count));
    assert!(checks(b"key", &folder, false, &count));
    assert_eq!(count.get(), 3);

    assert!(!checks(b"other", &folder, false, &count));
    assert_eq!(count.get(), 4);

    std::fs::write(directory.join("main.lua"), "return 22").expect("edit");
    assert!(!checks(b"key", &folder, false, &count));
    assert_eq!(count.get(), 5);

    assert!(checks(b"key", &folder, true, &count));
    std::fs::write(directory.join("extra.lua"), "return 3").expect("extra");
    assert!(!checks(b"key", &folder, false, &count));
    assert_eq!(count.get(), 7);
}
