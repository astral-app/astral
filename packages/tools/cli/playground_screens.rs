use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use serde_json::{Value, json};

use crate::flags::{Flags, environment};
use crate::repo;

const SCREENS: [&str; 5] = ["packages", "site", "public", "screens", ""];
const REDACTIONS: &str = ".config/astral/screen-redactions.toml";
const CDN: &str = "https://cdn.discordapp.com/";
const PUBLIC_HOSTS: [&str; 4] = [
    CDN,
    "https://media.discordapp.net/",
    "https://images-ext-1.discordapp.net/",
    "https://images-ext-2.discordapp.net/",
];
const AVATAR_PLACEHOLDER: &str = "/discord-icons/default_avatar_0.png";
const ICON_PLACEHOLDER: &str = "/screens/placeholder.svg";
const PERSONAL_IMAGES: [(&str, &str); 5] = [
    ("avatars/", AVATAR_PLACEHOLDER),
    ("guilds/", AVATAR_PLACEHOLDER),
    ("icons/", ICON_PLACEHOLDER),
    ("clan-badges/", ICON_PLACEHOLDER),
    ("banners/", ""),
];
const FAKE_SNOWFLAKE_BASE: u64 = 1_100_000_000_000_000_000;
const SNOWFLAKE_DIGITS: std::ops::RangeInclusive<usize> = 15..=20;

fn personal_image(text: &str) -> Option<&'static str> {
    let path = text.strip_prefix(CDN)?;
    PERSONAL_IMAGES
        .iter()
        .find(|(prefix, _)| path.starts_with(prefix))
        .map(|(_, replacement)| *replacement)
}

pub struct Sanitizer {
    replacements: Vec<(String, String)>,
    snowflakes: BTreeMap<String, String>,
}

impl Sanitizer {
    pub fn new(replacements: Vec<(String, String)>) -> Self {
        Self {
            replacements,
            snowflakes: BTreeMap::new(),
        }
    }

    fn fake_snowflake(&mut self, real: &str) -> String {
        let next = FAKE_SNOWFLAKE_BASE + self.snowflakes.len() as u64;
        self.snowflakes
            .entry(real.to_owned())
            .or_insert_with(|| next.to_string())
            .clone()
    }

    fn replace_snowflakes(&mut self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut digits = String::new();
        for character in text.chars().chain(std::iter::once('\0')) {
            if character.is_ascii_digit() {
                digits.push(character);
                continue;
            }
            if SNOWFLAKE_DIGITS.contains(&digits.len()) {
                let fake = self.fake_snowflake(&digits);
                result.push_str(&fake);
            } else {
                result.push_str(&digits);
            }
            digits.clear();
            if character != '\0' {
                result.push(character);
            }
        }
        result
    }

    pub fn text(&mut self, text: &str) -> String {
        if let Some(replacement) = personal_image(text) {
            return replacement.to_owned();
        }
        let mut replaced = text.to_owned();
        for (private, public) in &self.replacements {
            replaced = replaced.replace(private.as_str(), public);
        }
        if PUBLIC_HOSTS.iter().any(|host| replaced.starts_with(host)) {
            return replaced;
        }
        self.replace_snowflakes(&replaced)
    }

    pub fn batch(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        let mut replace = |original: &[u8]| {
            let text = std::str::from_utf8(original).ok()?;
            let sanitized = self.text(text);
            (sanitized != text).then(|| sanitized.into_bytes())
        };
        astral_core::wire::transcode::map_strings(bytes, &mut replace)
    }
}

fn redactions() -> Result<Vec<(String, String)>, String> {
    let path = PathBuf::from(environment("HOME")).join(REDACTIONS);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Err(format!(
            "{} is missing; list private strings under [replace] as \"private\" = \"public\"",
            path.display()
        ));
    };
    let parsed: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut pairs: Vec<(String, String)> = parsed
        .get("replace")
        .and_then(toml::Value::as_table)
        .map(|table| {
            table
                .iter()
                .filter_map(|(private, public)| {
                    Some((private.clone(), public.as_str()?.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    pairs.sort_by_key(|(private, _)| std::cmp::Reverse(private.len()));
    Ok(pairs)
}

fn batch_files(capture: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(capture)
        .map_err(|error| format!("{}: {error}", capture.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect();
    files.sort_by_key(|path| {
        path.file_stem()
            .and_then(|stem| stem.to_str())
            .and_then(|stem| stem.parse::<u64>().ok())
            .unwrap_or(u64::MAX)
    });
    Ok(files)
}

fn property_names(capture: &Path) -> Result<Value, String> {
    let path = capture.join(astral_core::wire::properties::NAMES_FILE);
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

pub fn screen(capture: &Path, sanitizer: &mut Sanitizer) -> Result<Value, String> {
    let mut batches = Vec::new();
    for file in batch_files(capture)? {
        let bytes = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let sanitized = sanitizer
            .batch(&bytes)
            .ok_or_else(|| format!("Failed to read the batch {}", file.display()))?;
        batches.push(Value::String(
            base64::engine::general_purpose::STANDARD.encode(sanitized),
        ));
    }
    if batches.is_empty() {
        return Err(format!("{} holds no .bin batches", capture.display()));
    }
    Ok(json!({ "properties": property_names(capture)?, "batches": batches }))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("playground screen").parse(arguments)?;
    let [capture, name] = flags.rest.as_slice() else {
        return Err("usage: astral playground screen <capture directory> <name>".into());
    };
    let mut sanitizer = Sanitizer::new(redactions()?);
    let screen = screen(Path::new(capture), &mut sanitizer)?;
    let directory = repo::path(&SCREENS);
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let target = directory.join(format!("{name}.json"));
    std::fs::write(&target, screen.to_string())
        .map_err(|error| format!("{}: {error}", target.display()))?;
    println!("{}", target.display());
    Ok(())
}
