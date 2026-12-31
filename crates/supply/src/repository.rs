use std::path::{Path, PathBuf};

use crate::{File, InternalAddon, Languages, SEPARATOR};

pub const ENGLISH: &str = "en-US";
const REVIEW: &str = "review";

const LANGUAGE_FOLDER: &str = "crates/base/i18n";
const INTERNAL_FOLDER: &str = "packages/addons/internal";
const API: &str = "packages/sdk/library/astral.lua";
const PERMISSIONS: &str = "packages/sdk/permissions.toml";
const INTRODUCED: &str = "packages/sdk/introduced.toml";

const CODE: [&str; 2] = ["manifest.toml", "main.lua"];
const BYTECODE: &str = "luac";
const ADDON_LANGUAGES: &str = "i18n";

fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn read(relative: &str) -> String {
    let path = path(relative);

    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn sorted_entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    entries
}

fn has_extension(file: &Path, wanted: &str) -> bool {
    file.extension()
        .is_some_and(|extension| extension == wanted)
}

fn messages(locale: &str) -> toml::Table {
    read(&format!("{LANGUAGE_FOLDER}/{locale}.toml"))
        .parse()
        .unwrap_or_else(|error| panic!("{locale}: {error}"))
}

fn sorted_keys() -> Vec<String> {
    let mut keys: Vec<String> = messages(ENGLISH).into_iter().map(|(key, _)| key).collect();
    keys.sort_unstable();
    keys
}

/// The folders and files that decide what the other functions here return.
pub fn sources() -> Vec<PathBuf> {
    [LANGUAGE_FOLDER, INTERNAL_FOLDER, API].map(path).into()
}

pub fn locales() -> Vec<String> {
    let mut locales: Vec<String> = sorted_entries(&path(LANGUAGE_FOLDER))
        .iter()
        .filter(|file| has_extension(file, "toml"))
        .filter_map(|file| Some(file.file_stem()?.to_str()?.to_owned()))
        .filter(|name| name != REVIEW)
        .collect();
    locales.sort_unstable();
    locales
}

pub fn keys() -> String {
    sorted_keys().join(&SEPARATOR.to_string())
}

pub fn texts(locale: &str) -> Option<String> {
    if !locales().iter().any(|known| known == locale) {
        return None;
    }

    let table = messages(locale);

    let texts: Vec<&str> = sorted_keys()
        .iter()
        .map(|key| table.get(key).and_then(toml::Value::as_str).unwrap_or(""))
        .collect();

    Some(texts.join(&SEPARATOR.to_string()))
}

fn addon_files(folder: &Path) -> Vec<(String, PathBuf)> {
    let own = sorted_entries(folder).into_iter().filter(|file| {
        has_extension(file, BYTECODE) || CODE.iter().any(|name| file.ends_with(name))
    });

    let languages = sorted_entries(&folder.join(ADDON_LANGUAGES))
        .into_iter()
        .filter(|file| has_extension(file, "toml"));

    let mut files: Vec<(String, PathBuf)> = own
        .chain(languages)
        .filter_map(|file| {
            let name = file.strip_prefix(folder).ok()?.to_str()?.to_owned();
            Some((name, file))
        })
        .collect();
    files.sort();
    files
}

/// Each internal addon with the files that belong in the app: their path in its folder, and where they are.
pub fn internal_addon_files() -> Vec<(String, Vec<(String, PathBuf)>)> {
    sorted_entries(&path(INTERNAL_FOLDER))
        .into_iter()
        .filter(|folder| folder.is_dir())
        .filter_map(|folder| {
            let name = folder.file_name()?.to_str()?.to_owned();
            Some((name, addon_files(&folder)))
        })
        .collect()
}

pub fn languages() -> Languages {
    let names: Vec<&'static str> = locales().into_iter().map(|name| &*name.leak()).collect();

    Languages {
        names: names.leak(),
        keys,
        texts,
    }
}

pub fn internal_addons() -> &'static [InternalAddon] {
    let addons: Vec<InternalAddon> = internal_addon_files()
        .into_iter()
        .map(|(name, files)| {
            let files: Vec<File> = files
                .into_iter()
                .map(|(name, path)| {
                    let contents = std::fs::read(&path)
                        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
                    (&*name.leak(), &*contents.leak())
                })
                .collect();

            InternalAddon {
                name: name.leak(),
                files: files.leak(),
            }
        })
        .collect();

    addons.leak()
}

pub fn api() -> String {
    read(API)
}

pub fn permissions() -> &'static str {
    read(PERMISSIONS).leak()
}

pub fn introduced() -> &'static str {
    read(INTRODUCED).leak()
}
