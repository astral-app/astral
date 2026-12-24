use astral_tools::archives::{unpack_tar_gz, unpack_tar_xz};

fn tarball() -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(5);
    header.set_mode(0o755);
    header.set_cksum();
    builder
        .append_data(&mut header, "bin/tool", &b"hello"[..])
        .expect("file");
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_size(0);
    link.set_cksum();
    builder
        .append_link(&mut link, "bin/alias", "tool")
        .expect("link");
    builder.into_inner().expect("tar")
}

fn check(destination: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let tool = destination.join("bin/tool");
    assert_eq!(std::fs::read(&tool).expect("tool"), b"hello");
    assert_eq!(
        std::fs::metadata(&tool).expect("meta").permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(
        std::fs::read_link(destination.join("bin/alias")).expect("link"),
        std::path::Path::new("tool")
    );
}

#[test]
fn unpacks_xz_and_gzip_tarballs_with_modes_and_links() {
    let work = std::env::temp_dir().join(format!("astral-archives-{}", std::process::id()));
    std::fs::create_dir_all(&work).expect("work");
    let raw = tarball();

    let options = lzma_rust2::XzOptions::with_preset(1);
    let mut xz = lzma_rust2::XzWriter::new(Vec::new(), options).expect("xz");
    std::io::Write::write_all(&mut xz, &raw).expect("xz");
    std::fs::write(work.join("a.tar.xz"), xz.finish().expect("finish")).expect("write");
    unpack_tar_xz(&work.join("a.tar.xz"), &work.join("xz")).expect("unpack xz");
    check(&work.join("xz"));

    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &raw).expect("gz");
    std::fs::write(work.join("a.tar.gz"), gz.finish().expect("finish")).expect("write");
    unpack_tar_gz(&work.join("a.tar.gz"), &work.join("gz")).expect("unpack gz");
    check(&work.join("gz"));

    std::fs::remove_dir_all(work).expect("cleanup");
}
