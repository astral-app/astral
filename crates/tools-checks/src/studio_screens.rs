use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use astral_core::wire::capture::{CapturedScreen, Transition};
use serde_json::Value;

use crate::screen_text::{PIECE_KEYS, Pieces, TextPolicy, finds_word};
use astral_tools_build::flags::{Flags, environment};
use astral_tools_build::repo;

const SCREENS: [&str; 5] = ["apps", "web", "public", "screens", ""];
const ENGLISH: [&str; 5] = ["apps", "web", "public", "discord-strings", "en-GB.bin"];
const EMOJI: [&str; 6] = ["apps", "web", "src", "studio", "discord-data", "emoji.toml"];
const REDACTIONS: &str = ".config/astral/screen-redactions.toml";
const CDN: &str = "https://cdn.discordapp.com/";

const PUBLIC_HOSTS: [&str; 5] = [
    "https://media.tenor.com/",
    CDN,
    "https://media.discordapp.net/",
    "https://images-ext-1.discordapp.net/",
    "https://images-ext-2.discordapp.net/",
];

const AVATAR_PLACEHOLDER: &str = "/discord-icons/default_avatar_0.png";
const ICON_PLACEHOLDER: &str = "/screens/placeholder.svg";

const PERSONAL_IMAGES: [(&str, &str); 7] = [
    ("avatars/", AVATAR_PLACEHOLDER),
    ("guilds/", AVATAR_PLACEHOLDER),
    ("icons/", ICON_PLACEHOLDER),
    ("clan-badges/", ICON_PLACEHOLDER),
    ("banners/", ""),
    ("splashes/", ""),
    ("discovery-splashes/", ""),
];

const POSTED: [&str; 6] = [
    "https://cdn.discordapp.com/stickers/",
    "https://media.discordapp.net/stickers/",
    "https://cdn.discordapp.com/attachments/",
    "https://media.discordapp.net/attachments/",
    "https://images-ext-1.discordapp.net/",
    "https://images-ext-2.discordapp.net/",
];

const MIN_THUMBNAIL: usize = 20;
const PROFILE_ACTION: &str = "View Profile, ";
const CUSTOM_EMOJI: &str = "emojis/";
const COMMON_EMOJI: std::ops::RangeInclusive<u32> = 0x1f600..=0x1f64f;

const FAKE_SNOWFLAKE_BASE: u64 = 1_100_000_000_000_000_000;
const SNOWFLAKE_DIGITS: std::ops::RangeInclusive<usize> = 15..=20;

fn is_public(text: &str) -> bool {
    PUBLIC_HOSTS.iter().any(|host| text.starts_with(host))
}

fn is_blurred_picture(key: &str, text: &str) -> bool {
    let encoded = |character: char| character.is_ascii_alphanumeric() || "+/=".contains(character);

    text.starts_with("data:image/")
        || key == "placeholder" && text.len() >= MIN_THUMBNAIL && text.chars().all(encoded)
}

fn personal_image(text: &str) -> Option<&'static str> {
    if POSTED.iter().any(|prefix| text.starts_with(prefix)) {
        return Some(ICON_PLACEHOLDER);
    }

    let path = text.strip_prefix(CDN)?;
    PERSONAL_IMAGES
        .iter()
        .find(|(prefix, _)| path.starts_with(prefix))
        .map(|(_, replacement)| *replacement)
}

pub struct Sanitizer {
    replacements: Vec<(String, String)>,
    snowflakes: BTreeMap<String, String>,
    emoji: BTreeMap<String, u32>,
    pieces: Option<Pieces>,
    leak: Option<String>,
    pub seen: BTreeSet<(String, String)>,
}

impl Sanitizer {
    pub fn new(replacements: Vec<(String, String)>) -> Self {
        Self {
            replacements,
            snowflakes: BTreeMap::new(),
            emoji: BTreeMap::new(),
            pieces: None,
            leak: None,
            seen: BTreeSet::new(),
        }
    }

    fn fake_snowflake(&mut self, real: &str) -> String {
        let next = FAKE_SNOWFLAKE_BASE + self.snowflakes.len() as u64;
        self.snowflakes
            .entry(real.to_owned())
            .or_insert_with(|| next.to_string())
            .clone()
    }

    pub fn common_emoji(&mut self, text: &str) -> Option<String> {
        let path = text.strip_prefix(CDN)?.strip_prefix(CUSTOM_EMOJI)?;
        let id: String = path.chars().take_while(char::is_ascii_digit).collect();
        let count = COMMON_EMOJI.end() - COMMON_EMOJI.start() + 1;
        let next = COMMON_EMOJI.start() + u32::try_from(self.emoji.len()).ok()? % count;
        let code = self.emoji.entry(id).or_insert(next);
        Some(format!("emoji://{code:x}"))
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

    fn redacted(&self, text: &str) -> String {
        let mut replaced = text.to_owned();

        for (private, public) in &self.replacements {
            replaced = replaced.replace(private.as_str(), public);
        }

        replaced
    }

    pub fn text(&mut self, key: &str, text: &str) -> String {
        if is_blurred_picture(key, text) {
            return String::new();
        }

        if let Some(replacement) = personal_image(text) {
            return replacement.to_owned();
        }

        if let Some(common) = self.common_emoji(text) {
            return common;
        }

        if text.starts_with(PROFILE_ACTION) {
            return format!("{PROFILE_ACTION}nova");
        }

        let mut replaced = self.redacted(text);

        if let Some(pieces) = &self.pieces {
            replaced = pieces.apply(key, &replaced);
        }

        if is_public(&replaced) {
            return replaced;
        }

        self.replace_snowflakes(&replaced)
    }

    pub fn batch(&mut self, bytes: &[u8], names: &[Option<String>]) -> Option<Vec<u8>> {
        let mut replace = |key: &str, original: &[u8]| {
            let text = std::str::from_utf8(original).ok()?;
            let sanitized = self.text(key, text);
            self.seen.insert((key.to_owned(), sanitized.clone()));
            (sanitized != text).then(|| sanitized.into_bytes())
        };

        astral_core::wire::transcode::map_strings(bytes, names, &mut replace)
    }
}

struct Redactions {
    pairs: Vec<(String, String)>,
    keep: BTreeSet<String>,
}

fn official_strings() -> Result<Vec<String>, String> {
    let path = repo::path(&ENGLISH);
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let strings: BTreeMap<String, String> =
        postcard::from_bytes(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(strings.into_values().collect())
}

fn emoji_names() -> Result<Vec<String>, String> {
    let path = repo::path(&EMOJI);
    let table =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(table
        .lines()
        .filter(|line| line.starts_with("names"))
        .flat_map(|line| line.split('"').skip(1).step_by(2))
        .map(str::to_owned)
        .collect())
}

fn redactions() -> Result<Redactions, String> {
    let path = PathBuf::from(environment("HOME")).join(REDACTIONS);

    let Ok(text) = std::fs::read_to_string(&path) else {
        return Err(format!(
            "{} is missing; list private strings under [replace] as \"private\" = \"public\"",
            path.display()
        ));
    };

    let parsed: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let keep = parsed
        .get("keep")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str().map(str::to_owned))
        .collect();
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
    Ok(Redactions { pairs, keep })
}

fn batch_number(path: &Path) -> u64 {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.parse::<u64>().ok())
        .unwrap_or(u64::MAX)
}

fn batch_files(capture: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(capture)
        .map_err(|error| format!("{}: {error}", capture.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .collect();
    files.sort_by_key(|path| batch_number(path));
    Ok(files)
}

fn property_names(capture: &Path) -> Result<Value, String> {
    let path = capture.join(astral_core::wire::properties::NAMES_FILE);
    let text =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

fn name_list(properties: &Value) -> Vec<Option<String>> {
    properties
        .as_array()
        .into_iter()
        .flatten()
        .map(|name| name.as_str().map(str::to_owned))
        .collect()
}

fn read_batches(capture: &Path, through: u64) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    batch_files(capture)?
        .into_iter()
        .filter(|file| batch_number(file) <= through)
        .map(|file| {
            let bytes =
                std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
            Ok((file, bytes))
        })
        .collect()
}

fn private_pieces(
    files: &[(PathBuf, Vec<u8>)],
    names: &[Option<String>],
    sanitizer: &Sanitizer,
    policy: &mut TextPolicy,
) -> Pieces {
    let mut private = BTreeSet::new();
    let mut own = BTreeSet::new();

    for (_, bytes) in files {
        let mut collect = |key: &str, original: &[u8]| {
            let text = std::str::from_utf8(original).ok()?;
            let redacted = sanitizer.redacted(text);

            if policy.allowed(&redacted) {
                own.insert(redacted);
            } else if PIECE_KEYS.contains(&key) {
                private.insert(redacted);
            }

            None
        };

        astral_core::wire::transcode::map_strings(bytes, names, &mut collect);
    }

    Pieces::new(private, own)
}

fn leaked<'a>(seen: &BTreeSet<(String, String)>, pieces: &'a Pieces) -> Option<&'a String> {
    pieces.originals().find(|original| {
        original.chars().count() >= 4
            && seen.iter().any(|(_, text)| {
                !pieces.owns(text) && !is_public(text) && finds_word(text, original)
            })
    })
}

pub fn screen(
    capture: &Path,
    through: u64,
    sanitizer: &mut Sanitizer,
    policy: Option<&mut TextPolicy>,
) -> Result<CapturedScreen, String> {
    let properties = property_names(capture)?;
    let names = name_list(&properties);
    let files = read_batches(capture, through)?;

    if let Some(policy) = policy {
        sanitizer.pieces = Some(private_pieces(&files, &names, sanitizer, policy));
    }

    let mut outputs = Vec::new();

    for (file, bytes) in &files {
        let sanitized = sanitizer
            .batch(bytes, &names)
            .ok_or_else(|| format!("Failed to read the batch {}", file.display()))?;
        outputs.push(sanitized);
    }

    sanitizer.leak = sanitizer
        .pieces
        .as_ref()
        .and_then(|pieces| leaked(&sanitizer.seen, pieces))
        .cloned();

    if outputs.is_empty() {
        return Err(format!("{} holds no .bin batches", capture.display()));
    }

    Ok(CapturedScreen {
        properties: names,
        batches: outputs,
        flow: Vec::new(),
    })
}

fn flow(steps: &Path, through: u64) -> Result<Vec<Transition>, String> {
    let text =
        std::fs::read_to_string(steps).map_err(|error| format!("{}: {error}", steps.display()))?;
    let records: Vec<Value> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|error| format!("{}: {error}", steps.display()))
        })
        .collect::<Result<_, _>>()?;

    let settled = |index: usize| -> u64 {
        let next = records
            .get(index + 1)
            .and_then(|record| record["before"].as_u64());
        next.or_else(|| records[index]["after"].as_u64())
            .unwrap_or(0)
    };

    let text_of = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Ok(records
        .iter()
        .enumerate()
        .filter(|(index, record)| record["kind"] != "none" && settled(*index) <= through)
        .map(|(index, record)| Transition {
            label: text_of(&record["label"]),
            kind: text_of(&record["kind"]),
            x: record["x"].as_f64().unwrap_or_default(),
            y: record["y"].as_f64().unwrap_or_default(),
            from: if index == 0 { 0 } else { settled(index - 1) },
            to: settled(index),
        })
        .collect())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("studio screen")
        .boolean("dump")
        .string("interface", "")
        .string("through", "")
        .string("steps", "")
        .parse(arguments)?;

    let through = match flags.get("through").as_str() {
        "" => u64::MAX,
        value => value
            .parse::<u64>()
            .map_err(|error| format!("--through {value}: {error}"))?,
    };

    let [capture, name] = flags.rest.as_slice() else {
        return Err("usage: astral studio screen <capture directory> <name>".into());
    };

    let redactions = redactions()?;
    let mut sanitizer = Sanitizer::new(redactions.pairs);
    let interface = flags.get("interface");

    let mut policy = if interface.is_empty() {
        None
    } else {
        let binary = std::fs::read(&interface).map_err(|error| format!("{interface}: {error}"))?;
        let mut official = official_strings()?;
        official.extend(emoji_names()?);
        Some(TextPolicy::new(&redactions.keep, binary).with_official(official))
    };

    let mut screen = screen(Path::new(capture), through, &mut sanitizer, policy.as_mut())?;
    let steps = flags.get("steps");

    if !steps.is_empty() {
        screen.flow = flow(Path::new(&steps), through)?;
    }

    if flags.flag("dump") {
        for (private, public) in sanitizer.pieces.iter().flat_map(Pieces::replacements) {
            println!("replaced\t{}\t{public}", private.replace('\n', "\\n"));
        }

        for (key, text) in &sanitizer.seen {
            println!("{key}\t{}", text.replace('\n', "\\n"));
        }

        if let Some(leak) = &sanitizer.leak {
            println!("leaked\t{leak}");
        }

        return Ok(());
    }

    if let Some(leak) = &sanitizer.leak {
        return Err(format!(
            "a private string survived sanitizing ({} characters)",
            leak.len()
        ));
    }

    let directory = repo::path(&SCREENS);
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let target = directory.join(format!("{name}.bin"));
    std::fs::write(&target, astral_core::wire::capture::encode(&screen)?)
        .map_err(|error| format!("{}: {error}", target.display()))?;
    println!("{}", target.display());
    Ok(())
}

const IDENTIFIER_KEYS: [&str; 2] = ["accessibilityId", "testID"];

fn identifiers(screen: &CapturedScreen) -> BTreeSet<String> {
    let mut found = BTreeSet::new();

    for batch in &screen.batches {
        let mut collect = |key: &str, value: &[u8]| {
            if IDENTIFIER_KEYS.contains(&key)
                && let Ok(text) = std::str::from_utf8(value)
            {
                found.insert(text.to_owned());
            }
            None
        };
        astral_core::wire::transcode::map_strings(batch, &screen.properties, &mut collect);
    }

    found
}

fn named_properties(screen: &CapturedScreen) -> BTreeSet<String> {
    screen.properties.iter().flatten().cloned().collect()
}

fn listed(label: &str, items: &BTreeSet<&String>) -> Option<String> {
    (!items.is_empty()).then(|| {
        let names: Vec<&str> = items.iter().map(|item| item.as_str()).collect();
        format!("{label}: {}", names.join(", "))
    })
}

pub fn changes(old: &CapturedScreen, new: &CapturedScreen) -> Vec<String> {
    let (before, after) = (identifiers(old), identifiers(new));
    let (old_props, new_props) = (named_properties(old), named_properties(new));
    let mut found = Vec::new();

    if old.batches.len() != new.batches.len() {
        found.push(format!(
            "batches: {} -> {}; check the cut points in crates/phone/src/routes.rs",
            old.batches.len(),
            new.batches.len()
        ));
    }

    found.extend(listed("new ids", &after.difference(&before).collect()));
    found.extend(listed("gone ids", &before.difference(&after).collect()));
    found.extend(listed(
        "new properties",
        &new_props.difference(&old_props).collect(),
    ));
    found.extend(listed(
        "gone properties",
        &old_props.difference(&new_props).collect(),
    ));
    found
}

pub fn sanitized(capture: &Path) -> Result<CapturedScreen, String> {
    let redactions = redactions()?;
    let mut sanitizer = Sanitizer::new(redactions.pairs);
    let screen = screen(capture, u64::MAX, &mut sanitizer, None)?;

    match &sanitizer.leak {
        Some(leak) => Err(format!(
            "a private string survived sanitizing ({} characters)",
            leak.len()
        )),
        None => Ok(screen),
    }
}

pub fn committed(name: &str) -> Option<CapturedScreen> {
    let path = repo::path(&SCREENS).join(format!("{name}.bin"));
    astral_core::wire::capture::decode(&std::fs::read(path).ok()?).ok()
}

pub fn commit(name: &str, screen: &CapturedScreen) -> Result<PathBuf, String> {
    let target = repo::path(&SCREENS).join(format!("{name}.bin"));
    std::fs::write(&target, astral_core::wire::capture::encode(screen)?)
        .map_err(|error| format!("{}: {error}", target.display()))?;
    Ok(target)
}
