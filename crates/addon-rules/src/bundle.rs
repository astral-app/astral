//! What a bundle may hold: one theme, one shader and one pack of each type, all under the bundle's own id, and never code.

use toml::Table;

pub const FOLDER: &str = "bundles";
pub const MANIFEST: &str = "manifest.toml";
pub const SHADER_FILE: &str = "shader.wgsl";
pub const EMOJI_PART: &str = "emoji-pack/";

const CODE_KEYS: [&str; 4] = ["main", "permissions", "activate_on", "network_hosts"];
const DISCORD: &str = "discord";
const THEME_FILE: &str = "theme.toml";

#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: &'static str,
    pub path: &'static str,
    files: &'static [(&'static str, &'static [&'static str])],
}

pub const PARTS: [Part; 6] = [
    Part {
        kind: "theme",
        path: THEME_FILE,
        files: &[],
    },
    Part {
        kind: "icon-pack",
        path: "icon-pack/",
        files: &[("icons", &["png"])],
    },
    Part {
        kind: "emoji-pack",
        path: EMOJI_PART,
        files: &[("emoji", &["png"]), ("animated", &["webp"])],
    },
    Part {
        kind: "font-pack",
        path: "font-pack/",
        files: &[("fonts", &["ttf", "otf", "ttc"])],
    },
    Part {
        kind: "sound-pack",
        path: "sound-pack/",
        files: &[("sounds", &["mp3", "m4a", "wav", "caf", "aac"])],
    },
    Part {
        kind: "shader",
        path: "shader/",
        files: &[],
    },
];

impl Part {
    fn holds(&self, relative: &str) -> bool {
        if self.path == THEME_FILE {
            return relative == THEME_FILE;
        }

        let Some(inside) = relative.strip_prefix(self.path) else {
            return false;
        };

        inside == MANIFEST
            || (self.kind == "shader" && inside == SHADER_FILE)
            || inside.split_once('/').is_some_and(|(folder, name)| {
                self.files
                    .iter()
                    .any(|(known, extensions)| *known == folder && has_extension(name, extensions))
            })
    }

    fn manifest(&self) -> String {
        if self.path == THEME_FILE {
            THEME_FILE.to_owned()
        } else {
            format!("{}{MANIFEST}", self.path)
        }
    }
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    !name.contains('/')
        && name.rsplit_once('.').is_some_and(|(stem, extension)| {
            !stem.is_empty()
                && extensions
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// The part a file belongs to, or nothing for the bundle's own manifest and for files no bundle may hold.
pub fn part_of(relative: &str) -> Option<&'static Part> {
    PARTS.iter().find(|part| part.holds(relative))
}

fn code_problems(path: &str, manifest: &Table) -> Vec<String> {
    CODE_KEYS
        .iter()
        .filter(|key| manifest.contains_key(**key))
        .map(|key| format!("{path} has \"{key}\"; a bundle never holds code"))
        .collect()
}

fn manifest_problems(id: &str, path: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let Some(manifest) = read(path).and_then(|text| toml::from_str::<Table>(&text).ok()) else {
        return vec![format!("{path} is missing or does not parse")];
    };

    let mut problems = code_problems(path, &manifest);
    let text = |key: &str| manifest.get(key).and_then(toml::Value::as_str);

    if text("id") != Some(id) {
        problems.push(format!("{path} should have the bundle's id \"{id}\""));
    }

    if text("name").is_none_or(str::is_empty) {
        problems.push(format!("{path} has no name"));
    }

    if path == THEME_FILE && !manifest.get("colors").is_some_and(toml::Value::is_table) {
        problems.push(format!("{path} has no [colors]"));
    }

    problems
}

pub fn problems(id: &str, files: &[&str], read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let mut problems: Vec<String> = files
        .iter()
        .filter(|file| **file != MANIFEST && part_of(file).is_none())
        .map(|file| {
            format!("{file} does not belong in a bundle, which holds a theme, a shader and packs, never code")
        })
        .collect();

    if id == DISCORD {
        problems.push(format!("a bundle cannot be called \"{DISCORD}\""));
    }

    if astral_sync_format::is_own_theme(id) {
        problems.push(format!(
            "\"{id}\" is kept for the themes people make themselves"
        ));
    }

    problems.extend(manifest_problems(id, MANIFEST, read));

    let present: Vec<&Part> = PARTS
        .iter()
        .filter(|part| files.iter().any(|file| part.holds(file)))
        .collect();

    if present.is_empty() {
        problems.push("a bundle needs at least one theme, shader or pack".to_owned());
    }

    for part in present {
        problems.extend(manifest_problems(id, &part.manifest(), read));

        if part.kind == "shader" && !files.contains(&"shader/shader.wgsl") {
            problems.push("shader/shader.wgsl is missing".to_owned());
        }
    }

    problems
}
