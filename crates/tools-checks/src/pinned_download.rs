use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

fn sha256_file(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("{}: {error}", path.display()))?;

        if read == 0 {
            return Ok(astral_tools_build::hex::lower(&hasher.finalize()));
        }

        hasher.update(&buffer[..read]);
    }
}

fn download(url: &str, destination: &Path) -> Result<(), String> {
    eprintln!("downloading {url}");
    let response = ureq::get(url)
        .call()
        .map_err(|error| format!("Failed to download {url}: {error}"))?;
    let mut file = File::create(destination)
        .map_err(|error| format!("Failed to create {}: {error}", destination.display()))?;
    std::io::copy(&mut response.into_body().into_reader(), &mut file)
        .map_err(|error| format!("Failed to download {url}: {error}"))?;

    Ok(())
}

/// Downloads a .tar.gz file, checks it against its SHA-256 and unpacks it into a folder.
pub fn unpack(url: &str, digest: &str, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let archive = folder.join(format!("download-{}.tar.gz", std::process::id()));

    let unpacked = download(url, &archive).and_then(|()| {
        if sha256_file(&archive)? != digest {
            return Err(format!("{url} does not match its pinned SHA-256"));
        }

        astral_tools_build::archives::unpack_tar_gz(&archive, folder)
    });

    let _ = std::fs::remove_file(&archive);
    unpacked
}
