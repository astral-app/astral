use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256, Sha512};

const DEBS: &str = "debs";

const RELEASE_FIELDS: [(&str, &str); 7] = [
    ("Origin", "astral"),
    ("Label", "astral"),
    ("Suite", "stable"),
    ("Codename", "ios"),
    ("Architectures", "iphoneos-arm64 iphoneos-arm64e"),
    ("Components", "main"),
    ("Description", "astral alpha builds"),
];

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn package_entry(control: &str, filename: &str, deb: &[u8]) -> String {
    format!(
        "{control}\nFilename: {filename}\nSize: {}\nSHA256: {}\nSHA512: {}\n",
        deb.len(),
        hex(&Sha256::digest(deb)),
        hex(&Sha512::digest(deb))
    )
}

pub fn release(files: &[(&str, &[u8])]) -> String {
    let mut out: String = RELEASE_FIELDS
        .iter()
        .map(|(key, value)| format!("{key}: {value}\n"))
        .collect();

    for (title, digest) in [("SHA256", 0), ("SHA512", 1)] {
        out.push_str(&format!("{title}:\n"));

        for (name, contents) in files {
            let sum = if digest == 0 {
                hex(&Sha256::digest(contents))
            } else {
                hex(&Sha512::digest(contents))
            };

            out.push_str(&format!(" {sum} {} {name}\n", contents.len()));
        }
    }

    out
}

fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    std::fs::write(path, contents).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = astral_tools_support::flags::Flags::new("apt-repo")
        .string("base", crate::apt_site::DEFAULT_BASE)
        .parse(arguments)?;
    let base = flags.get("base");

    let [directory] = flags.rest.as_slice() else {
        return Err(
            "usage: astral apt-repo [--base <repo URL>] <repo directory with debs/>".into(),
        );
    };

    let root = Path::new(directory);
    let mut debs: Vec<_> = std::fs::read_dir(root.join(DEBS))
        .map_err(|error| format!("{}: {error}", root.join(DEBS).display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "deb"))
        .collect();
    debs.sort();
    let mut packages = String::new();

    for path in &debs {
        let deb = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let control = astral_packaging::deb_reader::control(&deb)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let control = crate::apt_site::with_depiction(&control, &base);
        packages.push_str(&package_entry(&control, &format!("{DEBS}/{name}"), &deb));
        packages.push('\n');
    }

    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gzip.write_all(packages.as_bytes())
        .map_err(|error| error.to_string())?;
    let compressed = gzip.finish().map_err(|error| error.to_string())?;
    write(&root.join("Packages"), packages.as_bytes())?;
    write(&root.join("Packages.gz"), &compressed)?;
    write(
        &root.join("Release"),
        release(&[
            ("Packages", packages.as_bytes()),
            ("Packages.gz", &compressed),
        ])
        .as_bytes(),
    )?;
    crate::apt_site::write_site(root, &base, &packages)?;
    println!("indexed {} packages in {}", debs.len(), root.display());

    Ok(())
}
