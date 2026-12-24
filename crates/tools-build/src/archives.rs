use std::io::{BufReader, Read};
use std::path::Path;

use lzma_rust2::XzReader;

fn open(archive: &Path) -> Result<BufReader<std::fs::File>, String> {
    std::fs::File::open(archive)
        .map(BufReader::new)
        .map_err(|error| format!("Failed to open {}: {error}", archive.display()))
}

fn unpack(reader: impl Read, archive: &Path, destination: &Path) -> Result<(), String> {
    let mut tarball = tar::Archive::new(reader);
    tarball.set_preserve_permissions(true);
    tarball
        .unpack(destination)
        .map_err(|error| format!("Failed to unpack {}: {error}", archive.display()))
}

pub fn unpack_tar_xz(archive: &Path, destination: &Path) -> Result<(), String> {
    unpack(XzReader::new(open(archive)?, true), archive, destination)
}

pub fn unpack_tar_gz(archive: &Path, destination: &Path) -> Result<(), String> {
    unpack(
        flate2::read::GzDecoder::new(open(archive)?),
        archive,
        destination,
    )
}
