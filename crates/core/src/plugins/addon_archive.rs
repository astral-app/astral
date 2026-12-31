use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

use serde_json::Value;

use crate::plugins::signatures::signed_files;
use crate::support::crypto::{hex, sha256};
use crate::support::disk;
use crate::support::files::write_atomically;
use crate::support::toml_json;

pub const ARCHIVE_LIMIT: usize = 4 << 20;
const UNPACKED_LIMIT: usize = 2 << 20;
const MAX_ENTRIES: usize = 256;
const SIGNATURE: &str = "signature";
const MANIFEST: &str = "manifest.toml";

pub struct Archive {
    pub identifier: String,
    pub manifest: Value,
    pub files: BTreeMap<String, Vec<u8>>,
    pub signature: Option<Vec<u8>>,
}

impl Archive {
    pub fn name(&self) -> String {
        self.manifest["name"]
            .as_str()
            .unwrap_or(&self.identifier)
            .to_owned()
    }

    pub fn description(&self) -> String {
        self.manifest["description"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    pub fn signed_by(&self, public_key: &[u8]) -> bool {
        let Some(listed) = self
            .signature
            .as_deref()
            .and_then(|signature| signed_files(public_key, signature))
        else {
            return false;
        };

        listed.len() == self.files.len()
            && listed.iter().all(|(path, digest)| {
                self.files
                    .get(path)
                    .is_some_and(|contents| hex(&sha256(contents)) == *digest)
            })
    }
}

fn safe_relative(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && !path.contains(['\\', '\0'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

fn shared_folder(names: &[String]) -> Option<String> {
    let (first, _) = names.first()?.split_once('/')?;
    let prefix = format!("{first}/");

    names
        .iter()
        .all(|name| name.starts_with(&prefix))
        .then_some(prefix)
}

fn unpack(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    if bytes.len() > ARCHIVE_LIMIT {
        return Err("the archive is larger than 4 MiB".to_owned());
    }

    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| "the file is not a zip archive".to_owned())?;

    if zip.len() > MAX_ENTRIES {
        return Err("the archive has too many files".to_owned());
    }

    let mut entries = Vec::new();
    let mut total = 0usize;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|_| "the archive could not be read".to_owned())?;

        let Ok(name) = entry.name().map(|name| name.into_owned()) else {
            return Err("the archive has a file name that is not UTF-8".to_owned());
        };

        if entry.is_dir() || name.starts_with("__MACOSX/") || name.ends_with(".DS_Store") {
            continue;
        }

        let mut contents = Vec::new();
        let remaining = UNPACKED_LIMIT.saturating_sub(total) as u64 + 1;
        (&mut entry)
            .take(remaining)
            .read_to_end(&mut contents)
            .map_err(|_| "the archive could not be read".to_owned())?;
        total += contents.len();

        if total > UNPACKED_LIMIT {
            return Err("the unpacked addon is larger than 2 MiB".to_owned());
        }

        entries.push((name, contents));
    }

    let names: Vec<String> = entries.iter().map(|(name, _)| name.clone()).collect();

    let prefix = if names.iter().any(|name| name == MANIFEST) {
        None
    } else {
        shared_folder(&names)
    };

    let mut files = BTreeMap::new();

    for (name, contents) in entries {
        let relative = match &prefix {
            Some(prefix) => name
                .strip_prefix(prefix.as_str())
                .unwrap_or(&name)
                .to_owned(),
            None => name,
        };

        if !safe_relative(&relative) {
            return Err(format!("the archive has an unsafe path: {relative}"));
        }

        files.insert(relative, contents);
    }

    Ok(files)
}

pub fn read(bytes: &[u8]) -> Result<Archive, String> {
    let mut files = unpack(bytes)?;
    let signature = files.remove(SIGNATURE);
    let manifest = files
        .get(MANIFEST)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(toml_json::parse)
        .ok_or_else(|| "the archive has no manifest.toml".to_owned())?;
    let identifier = manifest["id"].as_str().unwrap_or_default().to_owned();

    if !crate::plugins::marketplace::valid_plugin_identifier(&identifier) {
        return Err("the manifest has an invalid id".to_owned());
    }

    let main = manifest["main"].as_str().unwrap_or("main.lua");

    if !files.contains_key(main) {
        return Err(format!("the archive has no {main}"));
    }

    Ok(Archive {
        identifier,
        manifest,
        files,
        signature,
    })
}

pub fn install(plugins: &Path, archive: &Archive, keep_signature: bool) -> Result<String, String> {
    let identifier = archive.identifier.as_str();
    let staging = plugins.join(format!(".{identifier}.installing"));
    let _ = disk::remove_dir_all(&staging);

    for (relative, contents) in &archive.files {
        let path = staging.join(relative);

        if let Some(parent) = path.parent() {
            let _ = disk::create_dir_all(parent);
        }

        if !write_atomically(&path, contents) {
            let _ = disk::remove_dir_all(&staging);
            return Err("could not write the addon files".to_owned());
        }
    }

    if let Some(signature) = archive.signature.as_ref().filter(|_| keep_signature)
        && !write_atomically(&staging.join(SIGNATURE), signature)
    {
        let _ = disk::remove_dir_all(&staging);
        return Err("could not write the addon files".to_owned());
    }

    super::rollback::replace_keeping_previous(plugins, identifier, &staging)?;
    Ok(identifier.to_owned())
}
