use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::files;
use crate::repo;
use crate::signing;

pub const FILE: [&str; 3] = ["packages", "catalog", "addons.zdict"];
const DICTIONARY_SIZE: usize = 64 << 10;
const LEVEL: i32 = 19;
const TEXT_EXTENSIONS: [&str; 7] = ["toml", "lua", "luac", "json", "md", "txt", "files"];
const MAX_SAMPLE: usize = 256 << 10;

pub fn compressible(path: &Path) -> bool {
    let name = signing::name_of(path);

    name == "signature"
        || path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| TEXT_EXTENSIONS.contains(&extension))
}

fn addon_files() -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();

    for folder in repo::plugin_folders()? {
        let mut signed = signing::signed_paths(&folder)?;
        signed.push("signature".into());
        paths.extend(signed.into_iter().map(|relative| folder.join(relative)));
    }

    for folder in repo::pack_folders()? {
        let mut signed = signing::pack_paths(&folder)?;
        signed.push("signature".into());
        paths.extend(signed.into_iter().map(|relative| folder.join(relative)));
    }

    paths.extend(files::glob(&repo::path(&[
        "packages", "addons", "themes", "*.toml",
    ])));
    paths.retain(|path| compressible(path));

    Ok(paths)
}

fn samples() -> Result<Vec<Vec<u8>>, String> {
    Ok(addon_files()?
        .iter()
        .filter_map(|path| std::fs::read(path).ok())
        .filter(|contents| !contents.is_empty() && contents.len() <= MAX_SAMPLE)
        .collect())
}

pub fn digest(dictionary: &[u8]) -> String {
    Sha256::digest(dictionary)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn with_dictionary_line(index: &str, digest: &str) -> String {
    let line = format!("dictionary = \"{digest}\"");
    let mut lines: Vec<String> = index
        .lines()
        .filter(|existing| !existing.starts_with("dictionary = "))
        .map(str::to_owned)
        .collect();

    match lines.iter().position(|existing| existing == "[astral]") {
        Some(section) => lines.insert(section + 1, line),
        None => lines
            .splice(0..0, ["[astral]".to_owned(), line, String::new()])
            .for_each(drop),
    }

    lines.join("\n") + "\n"
}

pub fn read() -> Option<Vec<u8>> {
    std::fs::read(repo::path(&FILE))
        .ok()
        .filter(|bytes| !bytes.is_empty())
}

pub fn compress(dictionary: &[u8], contents: &[u8]) -> Result<Vec<u8>, String> {
    zstd::bulk::Compressor::with_dictionary(LEVEL, dictionary)
        .and_then(|mut compressor| compressor.compress(contents))
        .map_err(|error| error.to_string())
}

pub fn write_compressed(dictionary: &[u8], root: &Path) -> Result<usize, String> {
    let mut targets = Vec::new();
    files::walk(root, &|_| false, &mut |path| {
        if compressible(path) && signing::name_of(path) != "index.toml" {
            targets.push(path.to_path_buf());
        }
    });

    for path in &targets {
        let contents =
            std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let compressed = compress(dictionary, &contents)?;
        let mut name = path.clone().into_os_string();
        name.push(".zst");
        std::fs::write(&name, compressed).map_err(|error| error.to_string())?;
    }

    Ok(targets.len())
}

pub fn run(_arguments: &[String]) -> Result<(), String> {
    let samples = samples()?;
    let dictionary = zstd::dict::from_samples(&samples, DICTIONARY_SIZE)
        .map_err(|error| format!("could not train the dictionary: {error}"))?;
    std::fs::write(repo::path(&FILE), &dictionary).map_err(|error| error.to_string())?;

    let index_path = repo::path(&[repo::CATALOG]);
    let index = std::fs::read_to_string(&index_path).map_err(|error| error.to_string())?;
    std::fs::write(
        &index_path,
        with_dictionary_line(&index, &digest(&dictionary)),
    )
    .map_err(|error| error.to_string())?;

    println!(
        "trained a {} KiB dictionary from {} addon files; run astral sign to re-sign the catalog",
        dictionary.len() >> 10,
        samples.len()
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dictionary_line_sits_under_the_astral_section_once() {
        let index = "[astral]\nversion = \"0.14.0\"\n\n[[plugins]]\nid = \"a\"\n";
        let once = with_dictionary_line(index, "aa");
        let twice = with_dictionary_line(&once, "bb");

        assert_eq!(
            once,
            "[astral]\ndictionary = \"aa\"\nversion = \"0.14.0\"\n\n[[plugins]]\nid = \"a\"\n"
        );
        assert_eq!(twice, once.replace("aa", "bb"));
    }

    #[test]
    fn compressed_files_round_trip_through_the_dictionary() {
        let samples: Vec<Vec<u8>> = (0..64)
            .map(|index| format!("id = \"astral.sample-{index}\"\nname = \"Sample {index}\"\nversion = \"0.0.{index}\"\n").into_bytes())
            .collect();
        let dictionary = zstd::dict::from_samples(&samples, 4096).unwrap();
        let contents = b"id = \"astral.sample-99\"\nname = \"Sample 99\"\nversion = \"0.0.99\"\n";
        let compressed = compress(&dictionary, contents).unwrap();
        let restored = zstd::bulk::Decompressor::with_dictionary(&dictionary)
            .unwrap()
            .decompress(&compressed, 1 << 10)
            .unwrap();

        assert_eq!(restored, contents);
        assert!(zstd::bulk::decompress(&compressed, 1 << 10).is_err());
    }
}
