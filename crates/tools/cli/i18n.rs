use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

const SOURCE_EXTENSION: &str = "json";
const TARGET_EXTENSION: &str = "toml";

fn read_messages(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let parsed: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let object = parsed
        .as_object()
        .ok_or_else(|| format!("{}: not an object", path.display()))?;

    Ok(object
        .iter()
        .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_owned())))
        .collect())
}

pub fn toml_messages(messages: &BTreeMap<String, String>) -> String {
    messages
        .iter()
        .map(|(key, text)| format!("{key} = {}\n", toml::Value::String(text.clone())))
        .collect()
}

fn keep(messages: BTreeMap<String, String>, keys: Option<&[String]>) -> BTreeMap<String, String> {
    match keys {
        Some(keys) => messages
            .into_iter()
            .filter(|(key, _)| keys.contains(key))
            .collect(),
        None => messages,
    }
}

pub fn import(source: &Path, target: &Path, keys: Option<&[String]>) -> Result<usize, String> {
    let entries =
        std::fs::read_dir(source).map_err(|error| format!("{}: {error}", source.display()))?;
    std::fs::create_dir_all(target).map_err(|error| format!("{}: {error}", target.display()))?;
    let mut written = 0;

    for entry in entries.flatten() {
        let path = entry.path();

        if path.extension().and_then(|extension| extension.to_str()) != Some(SOURCE_EXTENSION) {
            continue;
        }

        let messages = keep(read_messages(&path)?, keys);

        if messages.is_empty() {
            continue;
        }

        let name = path.with_extension(TARGET_EXTENSION);
        let file = target.join(name.file_name().unwrap_or_default());
        std::fs::write(&file, toml_messages(&messages))
            .map_err(|error| format!("{}: {error}", file.display()))?;
        written += 1;
    }

    Ok(written)
}

const CORE_I18N: [&str; 3] = ["crates", "base", "i18n"];
const ENGLISH: &str = "en-US";
const REVIEW_FILE: &str = "review";
const ENGLISH_VARIANT_PREFIX: &str = "en-";
const DISCORD_ENGLISH: [&str; 2] = ["en-US", "en-GB"];
const IMPORT_USAGE: &str =
    "usage: astral i18n import <unbound i18n dir> <plugin i18n dir> [--keys A,B]";
const USAGE: &str = "usage: astral i18n import <unbound i18n dir> <plugin i18n dir> [--keys A,B] | coverage [--min <percent>] | borrow --ipa <Discord.ipa>";

type Messages = BTreeMap<String, String>;

fn read_toml_messages(path: &Path) -> Result<Messages, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let table: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(table
        .into_iter()
        .filter_map(|(key, value)| match value {
            toml::Value::String(text) if !text.is_empty() => Some((key, text)),
            _ => None,
        })
        .collect())
}

fn core_locales() -> Result<BTreeMap<String, Messages>, String> {
    let directory = crate::repo::path(&CORE_I18N);
    let mut locales = BTreeMap::new();

    for entry in std::fs::read_dir(&directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .flatten()
    {
        let path = entry.path();

        if path.extension().and_then(|extension| extension.to_str()) != Some(TARGET_EXTENSION) {
            continue;
        }

        let Some(locale) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };

        if locale == REVIEW_FILE {
            continue;
        }

        locales.insert(locale.to_owned(), read_toml_messages(&path)?);
    }

    Ok(locales)
}

fn review_counts() -> Result<BTreeMap<String, usize>, String> {
    let path = crate::repo::path(&CORE_I18N).join(format!("{REVIEW_FILE}.{TARGET_EXTENSION}"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(BTreeMap::new());
    };
    let table: toml::Table =
        toml::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;

    Ok(table
        .into_iter()
        .map(|(locale, keys)| (locale, keys.as_array().map_or(0, Vec::len)))
        .collect())
}

pub fn coverage_percent(english: &Messages, messages: &Messages) -> usize {
    let translated = english
        .keys()
        .filter(|key| messages.contains_key(*key))
        .count();

    (translated * 100).checked_div(english.len()).unwrap_or(100)
}

fn coverage(arguments: &[String]) -> Result<(), String> {
    let minimum = match arguments {
        [] => 0,
        [flag, value] if flag == "--min" => value
            .parse::<usize>()
            .map_err(|error| format!("--min {value}: {error}"))?,
        _ => return Err(USAGE.into()),
    };
    let locales = core_locales()?;
    let english = locales
        .get(ENGLISH)
        .ok_or_else(|| format!("{ENGLISH}.toml is missing"))?;
    let review = review_counts()?;
    let mut below = Vec::new();

    println!(
        "| Locale | Translated | Machine, awaiting review | Coverage |\n| --- | --- | --- | --- |"
    );

    for (locale, messages) in locales
        .iter()
        .filter(|(locale, _)| !locale.starts_with(ENGLISH_VARIANT_PREFIX))
    {
        let percent = coverage_percent(english, messages);
        let translated = english
            .keys()
            .filter(|key| messages.contains_key(*key))
            .count();
        let machine = review.get(locale).copied().unwrap_or(0);
        println!(
            "| {locale} | {translated} of {} | {machine} | {percent}% |",
            english.len()
        );

        if percent < minimum {
            below.push(format!("{locale} ({percent}%)"));
        }
    }

    if below.is_empty() {
        Ok(())
    } else {
        Err(format!("below {minimum}%: {}", below.join(", ")))
    }
}

fn discord_english(discord: &BTreeMap<String, Messages>) -> Option<&Messages> {
    DISCORD_ENGLISH
        .iter()
        .find_map(|locale| discord.get(*locale))
}

pub fn borrowed(
    english: &Messages,
    current: &Messages,
    discord_english: &Messages,
    discord_locale: &Messages,
) -> Messages {
    let by_text: BTreeMap<&str, &str> = discord_english
        .iter()
        .map(|(key, text)| (text.as_str(), key.as_str()))
        .collect();

    english
        .iter()
        .filter(|(key, _)| !current.contains_key(*key))
        .filter_map(|(key, text)| {
            let discord_key = by_text.get(text.as_str())?;
            let translated = discord_locale.get(*discord_key)?;

            (translated != text).then(|| (key.clone(), translated.clone()))
        })
        .collect()
}

fn borrow(arguments: &[String]) -> Result<(), String> {
    let flags = crate::flags::Flags::new("i18n borrow")
        .string("ipa", "")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err(USAGE.into());
    }

    let discord = crate::discord_strings::read_locales(Path::new(&ipa))?;
    let source = discord_english(&discord).ok_or("Discord's strings have no English")?;
    let locales = core_locales()?;
    let english = locales
        .get(ENGLISH)
        .ok_or_else(|| format!("{ENGLISH}.toml is missing"))?;
    let directory = crate::repo::path(&CORE_I18N);
    let mut total = 0;

    for (locale, current) in locales.iter().filter(|(locale, _)| *locale != ENGLISH) {
        let Some(discord_locale) = discord.get(locale) else {
            continue;
        };
        let added = borrowed(english, current, source, discord_locale);

        if added.is_empty() {
            continue;
        }

        total += added.len();
        let mut merged = current.clone();
        merged.extend(added);
        let path = directory.join(format!("{locale}.{TARGET_EXTENSION}"));
        std::fs::write(&path, toml_messages(&merged))
            .map_err(|error| format!("{}: {error}", path.display()))?;
    }

    println!("borrowed {total} strings from Discord's translations");

    Ok(())
}

fn import_command(arguments: &[String]) -> Result<(), String> {
    let [source, target, rest @ ..] = arguments else {
        return Err(IMPORT_USAGE.into());
    };

    let keys: Option<Vec<String>> = match rest {
        [flag, list] if flag == "--keys" => Some(list.split(',').map(str::to_owned).collect()),
        [] => None,
        _ => return Err(IMPORT_USAGE.into()),
    };

    let written = import(Path::new(source), Path::new(target), keys.as_deref())?;
    println!("wrote {written} locales to {target}");

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [command, rest @ ..] if command == "import" => import_command(rest),
        [command, rest @ ..] if command == "coverage" => coverage(rest),
        [command, rest @ ..] if command == "borrow" => borrow(rest),
        _ => Err(USAGE.into()),
    }
}
