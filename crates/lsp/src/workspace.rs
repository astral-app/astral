use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "manifest.toml";
pub const SETTINGS: &str = "settings.toml";
const MAIN_MODULE: &str = "main";
const I18N: &str = "i18n";
const SOURCE_LOCALE: &str = "en-US.toml";
const PLURAL_FORMS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];
const TESTS: &str = "tests";
const SKIPPED_FOLDERS: [&str; 3] = [TESTS, "node_modules", "target"];

pub fn path_of(uri: &str) -> Option<PathBuf> {
    let encoded = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut rest = encoded.as_bytes();

    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%'
            && let Some(hex) = tail.get(..2)
            && let Ok(value) = u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16)
        {
            bytes.push(value);
            rest = &tail[2..];
            continue;
        }

        bytes.push(byte);
        rest = tail;
    }

    String::from_utf8(bytes).ok().map(PathBuf::from)
}

pub fn uri_of(path: &Path) -> String {
    let mut uri = String::from("file://");

    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }

    uri
}

pub fn plugin_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .find(|folder| folder.join(MANIFEST).is_file())
        .map(Path::to_path_buf)
}

pub fn module_file(root: &Path, module: &str) -> PathBuf {
    root.join(format!("{}.lua", module.replace('.', "/")))
}

pub fn lua_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect(root, &mut files);
    files.sort();
    files
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();

        if name.starts_with('.') {
            continue;
        }

        if path.is_dir() {
            if !SKIPPED_FOLDERS.contains(&name.as_ref()) {
                collect(&path, files);
            }
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            files.push(path);
        }
    }
}

/// The name that `require` takes for a file, or nothing for the main file.
pub fn module_name(root: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(root).ok()?.with_extension("");
    let parts: Vec<_> = relative
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();

    Some(parts.join(".")).filter(|name| name != MAIN_MODULE)
}

/// The language a translation is in, by the name of its file.
pub fn locale_of(file: &Path) -> Option<String> {
    let is_toml = file
        .extension()
        .is_some_and(|extension| extension == "toml");

    is_toml.then(|| {
        file.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    })?
}

pub fn locale_files(root: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join(I18N))
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .is_some_and(|extension| extension == "toml")
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|path| path.file_name().is_none_or(|name| name != SOURCE_LOCALE));
    files
}

/// The keys and texts of a plugin's English translations.
pub fn source_texts(root: &Path, files: &Files) -> Vec<(String, String)> {
    let Some(text) = files.read(&root.join(I18N).join(SOURCE_LOCALE)) else {
        return Vec::new();
    };

    text.lines()
        .filter_map(|line| {
            if let Some(plural) = line.trim().strip_prefix('[') {
                return Some((plural.strip_suffix(']')?.to_owned(), String::new()));
            }

            let (key, value) = line.split_once('=')?;
            let key = key.trim().trim_matches('"');
            let is_form = PLURAL_FORMS.contains(&key);

            (!is_form).then(|| (key.to_owned(), value.trim().trim_matches('"').to_owned()))
        })
        .collect()
}

pub struct Files<'a> {
    open: &'a BTreeMap<String, String>,
}

impl<'a> Files<'a> {
    pub fn new(open: &'a BTreeMap<String, String>) -> Self {
        Self { open }
    }

    pub fn read(&self, path: &Path) -> Option<String> {
        self.open
            .get(&uri_of(path))
            .cloned()
            .or_else(|| std::fs::read_to_string(path).ok())
    }

    /// An addon's translations by their language, as the text of their files.
    pub fn translations(&self, root: &Path) -> BTreeMap<String, String> {
        let folder = root.join(I18N);
        let open = self.open.keys().filter_map(|uri| path_of(uri));

        locale_files(root)
            .into_iter()
            .chain(open.filter(|path| path.parent() == Some(&folder)))
            .filter_map(|path| Some((locale_of(&path)?, self.read(&path)?)))
            .collect()
    }

    /// The files with an addon's tests.
    pub fn test_files(&self, root: &Path) -> Vec<PathBuf> {
        self.lua_files(&root.join(TESTS))
    }

    /// The Lua files of an addon, also those that are only open.
    pub fn lua_files(&self, root: &Path) -> Vec<PathBuf> {
        let mut files = lua_files(root);

        let open = self
            .open
            .keys()
            .filter_map(|uri| path_of(uri))
            .filter(|path| {
                path.extension().is_some_and(|extension| extension == "lua")
                    && path.strip_prefix(root).is_ok_and(|path| {
                        !path.components().any(|part| {
                            SKIPPED_FOLDERS
                                .iter()
                                .any(|skipped| part.as_os_str() == *skipped)
                        })
                    })
            });

        files.extend(open);
        files.sort();
        files.dedup();
        files
    }
}

pub fn toml_key(text: &str, key: &str) -> Option<(usize, usize)> {
    let mut offset = 0;

    for line in text.split('\n') {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let quoted = format!("\"{key}\"");
        let found = [key, quoted.as_str()].into_iter().find(|candidate| {
            trimmed
                .strip_prefix(candidate)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });

        if let Some(candidate) = found {
            let start = offset + indent + usize::from(candidate.starts_with('"'));
            return Some((start, start + key.len()));
        }

        if trimmed
            .strip_prefix('[')
            .and_then(|rest| rest.strip_prefix(key))
            .is_some_and(|rest| rest.starts_with(']'))
        {
            let start = offset + indent + 1;
            return Some((start, start + key.len()));
        }

        offset += line.len() + 1;
    }

    None
}

pub fn toml_string_value(text: &str, field: &str, value: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut offset = 0;
    let needle = format!("\"{value}\"");

    for line in text.split('\n') {
        let trimmed = line.trim_start();

        if let Some(rest) = trimmed.strip_prefix(field)
            && let Some(after) = rest.trim_start().strip_prefix('=')
            && after.trim() == needle
            && let Some(position) = line.rfind(&needle)
        {
            let start = offset + position + 1;
            spans.push((start, start + value.len()));
        }

        offset += line.len() + 1;
    }

    spans
}
