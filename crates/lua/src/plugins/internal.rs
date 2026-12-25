use std::path::{Path, PathBuf};

use super::package::STRING_ID_LOCALE;
use crate::support::locale::best_locale;

const FOLDER: &str = "internal";

type File = (&'static str, &'static [u8]);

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

const BYTECODE: &[(&str, &[File])] = include!(concat!(env!("OUT_DIR"), "/internal_bytecode.rs"));

const PLUGINS: &[InternalPlugin] = &[
    internal_plugin!("support-gate"),
    internal_plugin!("debug"),
    internal_plugin!("arrange"),
    internal_plugin!("app-icons"),
    internal_plugin!("cutout"),
    internal_plugin!("network-inspector"),
    internal_plugin!("badges"),
    internal_plugin!("storage-guard"),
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

    fn bytecode(&self) -> &'static [File] {
        BYTECODE
            .iter()
            .find(|(identifier, _)| *identifier == self.identifier)
            .map_or(&[], |(_, files)| files)
    }

    fn write(&self, directory: &Path, preferred: &[String]) -> bool {
        let languages = directory.join("i18n");

        remove_outdated_bytecode(directory, self.bytecode());

        self.files
            .iter()
            .chain(self.bytecode())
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

fn remove_outdated_bytecode(directory: &Path, current: &[File]) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        let is_current = current
            .iter()
            .any(|(name, _)| path.file_name().is_some_and(|file| file == *name));

        if !is_current && path.extension().is_some_and(|kind| kind == "luac") {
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
    fn internal_plugins_bring_their_bytecode_and_drop_outdated_files() {
        let base = folder("bytecode");
        let outdated = base.join("astral.debug/main.old.luac");
        std::fs::create_dir_all(outdated.parent().unwrap()).unwrap();
        std::fs::write(&outdated, "old").unwrap();
        extract(&base, &[]);
        assert!(!outdated.exists());

        for plugin in PLUGINS {
            let runs_on = |platform: &str| {
                plugin.bytecode().iter().any(|(name, _)| {
                    *name == "main.luac" || *name == format!("main.{platform}.luac")
                })
            };
            assert!(
                runs_on("ios") && runs_on("android"),
                "{}",
                plugin.identifier
            );
        }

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
