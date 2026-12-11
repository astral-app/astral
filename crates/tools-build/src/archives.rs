use std::io::{BufReader, Read};
use std::path::Path;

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
    let mut tar_bytes = Vec::new();
    lzma_rs::xz_decompress(&mut open(archive)?, &mut tar_bytes)
        .map_err(|error| format!("Failed to decompress {}: {error}", archive.display()))?;
    unpack(std::io::Cursor::new(tar_bytes), archive, destination)
}

pub fn unpack_tar_gz(archive: &Path, destination: &Path) -> Result<(), String> {
    unpack(
        flate2::read::GzDecoder::new(open(archive)?),
        archive,
        destination,
    )
}
