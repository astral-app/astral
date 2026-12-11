use astral_tools::lint::{TestArchive, test_archive};

#[test]
fn test_archive_reads_its_mode_and_path() {
    assert!(matches!(
        test_archive("write:target/tests.tar.zst"),
        Some(TestArchive::Write(path)) if path == "target/tests.tar.zst"
    ));
    assert!(matches!(
        test_archive("read:/tmp/tests.tar.zst"),
        Some(TestArchive::Read(path)) if path == "/tmp/tests.tar.zst"
    ));
}

#[test]
fn test_archive_ignores_anything_else() {
    for value in ["", "write:", "tests.tar.zst", "keep:tests.tar.zst"] {
        assert!(test_archive(value).is_none(), "{value}");
    }
}
