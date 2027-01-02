use std::path::{Path, PathBuf};

use astral_supply::{File, INTERNAL_ADDONS, InternalAddon};

use super::package::STRING_ID_LOCALE;
use crate::support::locale::best_locale;

const FOLDER: &str = "internal";
const PREFIX: &str = "astral.";

const CODE: [&str; 2] = ["manifest.toml", "main.lua"];
const TRANSLATIONS: &str = "i18n/";
const LANGUAGE_FILE: &str = ".toml";
const BYTECODE: &str = "luac";

const PLUGINS: [&str; 10] = [
    "support-gate",
    "debug",
    "arrange",
    "app-icons",
    "cutout",
    "network-inspector",
    "badges",
    "storage-guard",
    "theme-pictures",
    "local-addons",
];

struct InternalPlugin {
    addon: &'static InternalAddon,
}

fn plugins() -> impl Iterator<Item = InternalPlugin> {
    PLUGINS.iter().filter_map(|name| {
        INTERNAL_ADDONS
            .get()
            .iter()
            .find(|addon| addon.name == *name)
            .map(|addon| InternalPlugin { addon })
    })
}

fn language(name: &str) -> Option<&str> {
    name.strip_prefix(TRANSLATIONS)?.strip_suffix(LANGUAGE_FILE)
}

impl InternalPlugin {
    fn identifier(&self) -> String {
        format!("{PREFIX}{}", self.addon.name)
    }

    fn languages(&self) -> impl Iterator<Item = (&'static str, &'static File)> {
        self.addon
            .files
            .iter()
            .filter_map(|file| Some((language(file.0)?, file)))
    }

    fn languages_for(&self, preferred: &[String]) -> impl Iterator<Item = &'static File> {
        let available: Vec<String> = self
            .languages()
            .map(|(locale, _)| locale.to_owned())
            .collect();
        let best = best_locale(&available, preferred);

        self.languages()
            .filter(move |(locale, _)| {
                *locale == STRING_ID_LOCALE || best.as_deref() == Some(*locale)
            })
            .map(|(_, file)| file)
    }

    /// The signed bytecode: one file, or one per platform when the code asks for the platform.
    fn compiled(&self) -> impl Iterator<Item = &'static File> {
        self.addon
            .files
            .iter()
            .filter(|(name, _)| is_bytecode(Path::new(name)))
    }

    fn code(&self) -> impl Iterator<Item = &'static File> {
        self.addon
            .files
            .iter()
            .filter(|(name, _)| CODE.contains(name))
    }

    fn write(&self, directory: &Path, preferred: &[String]) -> bool {
        remove_other_bytecode(directory, self);

        self.code()
            .chain(self.compiled())
            .chain(self.languages_for(preferred))
            .all(|(name, contents)| write_if_changed(&directory.join(name), contents))
    }
}

fn is_bytecode(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == BYTECODE)
}

pub fn root_beside(plugins: &str) -> Option<PathBuf> {
    Path::new(plugins)
        .parent()
        .map(|parent| parent.join(FOLDER))
}

pub fn extract(root: &Path, preferred: &[String]) -> Vec<String> {
    plugins()
        .filter_map(|plugin| {
            let directory = root.join(plugin.identifier());

            plugin
                .write(&directory, preferred)
                .then(|| directory.to_string_lossy().into_owned())
        })
        .collect()
}

/// Bytecode of an earlier astral would run instead of the new code when only its file name changed.
fn remove_other_bytecode(directory: &Path, plugin: &InternalPlugin) {
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        let is_kept = plugin
            .compiled()
            .any(|(name, _)| entry.file_name().to_str() == Some(*name));

        if is_bytecode(&path) && !is_kept {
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

    use super::{PLUGINS, extract, plugins, root_beside};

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
        assert_eq!(plugins().count(), PLUGINS.len());

        for plugin in plugins() {
            let names: Vec<&str> = plugin.compiled().map(|(name, _)| *name).collect();
            assert!(
                names == ["main.luac"] || names == ["main.android.luac", "main.ios.luac"],
                "{}: {names:?}",
                plugin.addon.name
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

        for plugin in plugins() {
            let name = plugin.addon.name;
            let embedded: Vec<&str> = plugin.languages().map(|(locale, _)| locale).collect();
            assert_eq!(
                languages_in(&source.join(name).join("i18n")),
                embedded,
                "{name}"
            );
        }
    }
}
