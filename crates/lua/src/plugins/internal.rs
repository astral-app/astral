use std::path::{Path, PathBuf};

use super::package::STRING_ID_LOCALE;
use crate::support::locale::best_locale;

const FOLDER: &str = "internal";
const PREFIX: &str = "astral.";

type File = (&'static str, &'static [u8]);

const BYTECODE: &str = "luac";

/// The signed bytecode of each internal addon: one file, or one per platform when its code asks for the platform.
const COMPILED: &[(&str, &[File])] = include!(concat!(env!("OUT_DIR"), "/internal_bytecode.rs"));

struct InternalPlugin {
    identifier: &'static str,
    files: &'static [File],
    languages: &'static [File],
}

macro_rules! internal_bytes {
    ($($part:expr),+) => {
        include_bytes!(concat!("../../../../packages/addons/internal/", $($part),+))
    };
}

macro_rules! internal_files {
    ($plugin:literal, $($name:literal),+ $(,)?) => {
        &[$(($name, internal_bytes!($plugin, "/", $name))),+]
    };
}

macro_rules! internal_languages {
    ($plugin:literal, $($locale:literal),+ $(,)?) => {
        &[$(($locale, internal_bytes!($plugin, "/i18n/", $locale, ".toml"))),+]
    };
}

macro_rules! internal_plugin {
    ($plugin:literal) => {
        InternalPlugin {
            identifier: concat!("astral.", $plugin),
            files: internal_files!($plugin, "manifest.toml", "main.lua"),
            languages: internal_languages!(
                $plugin, "bg", "cs", "da", "de", "el", "en-GB", "en-US", "es-419", "es-ES", "fi",
                "fr", "hi", "hr", "hu", "id", "it", "ja", "ko", "lt", "nl", "no", "pl", "pt-BR",
                "ro", "ru", "sv-SE", "th", "tr", "uk", "vi", "zh-CN", "zh-TW",
            ),
        }
    };
}

const PLUGINS: &[InternalPlugin] = &[
    internal_plugin!("support-gate"),
    internal_plugin!("debug"),
    internal_plugin!("arrange"),
    internal_plugin!("app-icons"),
    internal_plugin!("cutout"),
    internal_plugin!("network-inspector"),
    internal_plugin!("badges"),
    internal_plugin!("storage-guard"),
    internal_plugin!("theme-pictures"),
];

impl InternalPlugin {
    fn languages_for(&self, preferred: &[String]) -> impl Iterator<Item = &'static File> {
        let available: Vec<String> = self
            .languages
            .iter()
            .map(|(locale, _)| (*locale).to_owned())
            .collect();
        let best = best_locale(&available, preferred);

        self.languages.iter().filter(move |(locale, _)| {
            *locale == STRING_ID_LOCALE || best.as_deref() == Some(*locale)
        })
    }

    fn compiled(&self) -> &'static [File] {
        COMPILED
            .iter()
            .find(|(name, _)| self.identifier.strip_prefix(PREFIX) == Some(*name))
            .map_or(&[], |(_, files)| *files)
    }

    fn write(&self, directory: &Path, preferred: &[String]) -> bool {
        let languages = directory.join("i18n");
        remove_other_bytecode(directory, self.compiled());

        self.files
            .iter()
            .chain(self.compiled())
            .all(|(name, contents)| write_if_changed(&directory.join(name), contents))
            && self.languages_for(preferred).all(|(locale, contents)| {
                write_if_changed(&languages.join(format!("{locale}.toml")), contents)
            })
    }
}

pub fn root_beside(plugins: &str) -> Option<PathBuf> {
    Path::new(plugins)
        .parent()
        .map(|parent| parent.join(FOLDER))
}

pub fn extract(root: &Path, preferred: &[String]) -> Vec<String> {
    PLUGINS
        .iter()
        .filter_map(|plugin| {
            let directory = root.join(plugin.identifier);

            plugin
                .write(&directory, preferred)
                .then(|| directory.to_string_lossy().into_owned())
        })
        .collect()
}

/// Bytecode of an earlier astral would run instead of the new code when only its file name changed.
fn remove_other_bytecode(directory: &Path, kept: &[File]) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        let is_bytecode = path
            .extension()
            .is_some_and(|extension| extension == BYTECODE);
        let is_kept = kept
            .iter()
            .any(|(name, _)| entry.file_name().to_str() == Some(*name));

        if is_bytecode && !is_kept {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn write_if_changed(path: &Path, contents: &[u8]) -> bool {
    if std::fs::read(path).is_ok_and(|existing| existing == contents) {
        return true;
    }

    path.parent()
        .is_some_and(|parent| std::fs::create_dir_all(parent).is_ok())
        && std::fs::write(path, contents).is_ok()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{PLUGINS, extract, root_beside};

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("astral-internal-{name}-{}", std::process::id()))
    }

    fn languages_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| {
                entry
                    .unwrap()
                    .path()
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn internal_plugins_extract_beside_the_plugin_folder() {
        let base = folder("files");
        let root = root_beside(&base.join("plugins").to_string_lossy()).unwrap();
        let directories = extract(&root, &[]);
        assert_eq!(directories.len(), PLUGINS.len());
        assert!(root.join("astral.support-gate/manifest.toml").is_file());
        assert!(root.join("astral.debug/main.luac").is_file());
        assert_eq!(extract(&root, &[]), directories);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn every_internal_plugin_brings_bytecode_for_both_platforms() {
        for plugin in PLUGINS {
            let names: Vec<&str> = plugin.compiled().iter().map(|(name, _)| *name).collect();
            assert!(
                names == ["main.luac"] || names == ["main.android.luac", "main.ios.luac"],
                "{}: {names:?}",
                plugin.identifier
            );
        }
    }

    #[test]
    fn an_update_takes_away_bytecode_it_no_longer_has() {
        let base = folder("stale");
        let stale = base.join("astral.debug/main.ios.luac");
        extract(&base, &[]);
        std::fs::write(&stale, "old").unwrap();
        extract(&base, &[]);
        assert!(!stale.exists());
        assert!(base.join("astral.debug/main.luac").is_file());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn internal_plugins_extract_only_the_language_in_use() {
        let base = folder("languages");
        extract(&base, &["de-AT".to_owned(), "fr-FR".to_owned()]);
        assert_eq!(
            languages_in(&base.join("astral.debug/i18n")),
            ["de", "en-US"]
        );
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn internal_plugins_embed_every_language_they_have() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons/internal");

        for plugin in PLUGINS {
            let name = plugin.identifier.trim_start_matches("astral.");
            let embedded: Vec<&str> = plugin.languages.iter().map(|(locale, _)| *locale).collect();
            assert_eq!(
                languages_in(&source.join(name).join("i18n")),
                embedded,
                "{name}"
            );
        }
    }
}
