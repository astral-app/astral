use std::path::Path;

use astral_tools_build::repo;
use serde::Serialize;

const EMOJI_MAGIC: &[u8] = b"LDEMOJI1";
const SETTINGS_MAGIC: &[u8] = b"LDSETT01";
const ZONES_MAGIC: &[u8] = b"LDTZDB01";
const VARIANT: u8 = 2;
const SUPPORTS_SKIN_TONES: u8 = 1;
const SKIN_TONE_CATEGORY: u8 = 8;
const CATEGORIES: [&str; 8] = [
    "people", "nature", "food", "activity", "travel", "objects", "symbols", "flags",
];
const OUTPUT: [&str; 5] = ["apps", "web", "src", "playground", "discord-data"];
const AVATARS: [&str; 4] = ["apps", "web", "public", "discord-avatars"];

#[derive(Debug, PartialEq, Serialize)]
pub struct Emoji {
    pub surrogates: String,
    pub names: Vec<String>,
    pub category: &'static str,
    pub skin_tones: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct SettingLabel {
    pub key: String,
    pub title: String,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], magic: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(magic) {
            return Err(format!("expected {}", String::from_utf8_lossy(magic)));
        }

        Ok(Self {
            bytes,
            at: magic.len(),
        })
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let end = self.at + length;
        let slice = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| format!("truncated at byte {}", self.at))?;
        self.at = end;

        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn short(&mut self) -> Result<u16, String> {
        let bytes = self.take(2)?;

        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn word(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;

        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn text(&mut self, length: usize) -> Result<String, String> {
        String::from_utf8(self.take(length)?.to_vec())
            .map_err(|error| format!("bad text at byte {}: {error}", self.at))
    }

    fn word_text(&mut self) -> Result<String, String> {
        let length = self.word()? as usize;

        self.text(length)
    }

    fn short_text(&mut self) -> Result<String, String> {
        let length = self.short()? as usize;

        self.text(length)
    }
}

pub fn emoji(bytes: &[u8]) -> Result<Vec<Emoji>, String> {
    let mut reader = Reader::new(bytes, EMOJI_MAGIC)?;
    let count = reader.word()?;
    let mut found = Vec::new();

    for _ in 0..count {
        let surrogates = reader.word_text()?;
        let names = (0..reader.byte()?)
            .map(|_| reader.word_text())
            .collect::<Result<Vec<_>, _>>()?;
        let category = reader.byte()?;
        let diversity = reader.byte()?;
        reader.take(6)?;

        if diversity == VARIANT || category == SKIN_TONE_CATEGORY {
            continue;
        }

        let Some(category) = CATEGORIES.get(category as usize) else {
            continue;
        };

        found.push(Emoji {
            surrogates,
            names,
            category,
            skin_tones: diversity == SUPPORTS_SKIN_TONES,
        });
    }

    Ok(found)
}

fn is_key(text: &str) -> bool {
    text.len() > 2
        && text
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_title(text: &str) -> bool {
    !text.is_empty() && !is_key(text) && text.chars().any(char::is_uppercase)
}

pub fn setting_labels(bytes: &[u8]) -> Result<Vec<SettingLabel>, String> {
    let mut reader = Reader::new(bytes, SETTINGS_MAGIC)?;
    let count = reader.short()?;
    let strings = (0..count)
        .map(|_| reader.short_text())
        .collect::<Result<Vec<_>, _>>()?;

    Ok(strings
        .windows(2)
        .filter(|pair| is_key(&pair[0]) && is_title(&pair[1]))
        .map(|pair| SettingLabel {
            key: pair[0].clone(),
            title: pair[1].clone(),
        })
        .collect())
}

pub fn zones(bytes: &[u8]) -> Result<Vec<String>, String> {
    let mut reader = Reader::new(bytes, ZONES_MAGIC)?;
    let count = reader.word()?;
    let mut names = Vec::new();

    for _ in 0..count {
        names.push(reader.word_text()?);
        reader.take(8)?;
    }

    Ok(names)
}

pub fn default_avatars(text: &str) -> Result<Vec<Vec<u8>>, String> {
    use base64::Engine;

    let uris: Vec<String> =
        serde_json::from_str(text).map_err(|error| format!("bad avatar list: {error}"))?;

    uris.iter()
        .map(|uri| {
            let data = uri
                .strip_prefix("data:image/png;base64,")
                .ok_or("avatar is not a PNG data URI")?;
            base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|error| format!("bad avatar data: {error}"))
        })
        .collect()
}

#[derive(Serialize)]
struct EmojiFile<'a> {
    emoji: &'a [Emoji],
}

#[derive(Serialize)]
struct SettingsFile<'a> {
    settings: &'a [SettingLabel],
}

#[derive(Serialize)]
struct ZonesFile<'a> {
    zones: &'a [String],
}

fn read(directory: &Path, name: &str) -> Result<Vec<u8>, String> {
    std::fs::read(directory.join(name)).map_err(|error| format!("Failed to read {name}: {error}"))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Failed to create {}: {error}", parent.display()))?;
    }

    std::fs::write(path, bytes)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))?;
    println!("wrote {}", repo::relative(path));

    Ok(())
}

fn write_toml(name: &str, value: &impl Serialize) -> Result<(), String> {
    let text =
        toml::to_string(value).map_err(|error| format!("Failed to encode {name}: {error}"))?;

    write(&repo::path(&OUTPUT).join(name), text.as_bytes())
}

pub fn run(directory: &Path) -> Result<(), String> {
    let emoji = emoji(&read(directory, "emoji-data.bin")?)?;
    let settings = setting_labels(&read(directory, "settings-search.bin")?)?;
    let zones = zones(&read(directory, "tzdb.bin")?)?;
    let avatars = default_avatars(&String::from_utf8_lossy(&read(
        directory,
        "nuf-default-avatars.json",
    )?))?;

    write_toml("emoji.toml", &EmojiFile { emoji: &emoji })?;
    write_toml(
        "settings-search.toml",
        &SettingsFile {
            settings: &settings,
        },
    )?;
    write_toml("zones.toml", &ZonesFile { zones: &zones })?;

    for (index, avatar) in avatars.iter().enumerate() {
        write(&repo::path(&AVATARS).join(format!("{index}.png")), avatar)?;
    }

    Ok(())
}
