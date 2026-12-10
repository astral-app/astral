use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use crate::flags::Flags;
use crate::repo;

const MAGIC: &[u8; 4] = b"LDP1";
const DATA: &str = "PhoenixFatClient.framework/Data/";
const PACK: &str = "strings.pack";
const DICTIONARY_PREFIX: &str = "zstd-dict-";
const PUBLIC: [&str; 4] = ["apps", "web", "public", "discord-strings"];
const LISTING: [&str; 6] = [
    "apps",
    "web",
    "src",
    "playground",
    "discord-strings",
    "locales.ts",
];
const MAXIMUM_ENTRY: usize = 16 << 20;

pub struct Entry {
    pub name: String,
    pub offset: usize,
    pub size: usize,
}

fn u16_at(data: &[u8], offset: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    )))
}

fn u32_at(data: &[u8], offset: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
    .ok()
}

pub fn entries(pack: &[u8]) -> Result<Vec<Entry>, String> {
    if pack.get(..4) != Some(MAGIC) {
        return Err("strings.pack does not start with LDP1".into());
    }

    let count = u32_at(pack, 4).ok_or("strings.pack has no entry count")?;
    let mut offset = 8;
    let mut found = Vec::with_capacity(count);

    for _ in 0..count {
        let length = u16_at(pack, offset).ok_or("strings.pack ends inside its index")?;
        let name = pack
            .get(offset + 2..offset + 2 + length)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .ok_or("strings.pack has a bad entry name")?
            .to_owned();
        offset += 2 + length;
        let start = u32_at(pack, offset).ok_or("strings.pack ends inside its index")?;
        let size = u32_at(pack, offset + 4).ok_or("strings.pack ends inside its index")?;
        offset += 8;

        if start.checked_add(size).is_none_or(|end| end > pack.len()) {
            return Err(format!("strings.pack entry {name} runs past the file"));
        }

        found.push(Entry {
            name,
            offset: start,
            size,
        });
    }

    Ok(found)
}

pub fn module_and_locale(name: &str) -> Option<(&str, &str)> {
    name.strip_prefix("strings-")?
        .strip_suffix(".json.zst")?
        .split_once('-')
}

pub fn messages(json: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let value: serde_json::Value =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let object = value
        .as_object()
        .ok_or("a strings module is not an object")?;

    Ok(object
        .iter()
        .filter(|(key, _)| !key.starts_with('#') && !key.contains('#'))
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect())
}

pub type Locales = BTreeMap<String, BTreeMap<String, String>>;

pub fn unpack(pack: &[u8], dictionary: &[u8]) -> Result<Locales, String> {
    let mut decompressor =
        zstd::bulk::Decompressor::with_dictionary(dictionary).map_err(|error| error.to_string())?;
    let mut locales = Locales::new();

    for entry in entries(pack)? {
        let Some((_, locale)) = module_and_locale(&entry.name) else {
            continue;
        };
        let frame = &pack[entry.offset..entry.offset + entry.size];
        let json = decompressor
            .decompress(frame, MAXIMUM_ENTRY)
            .map_err(|error| format!("{}: {error}", entry.name))?;
        locales
            .entry(locale.to_owned())
            .or_default()
            .extend(messages(&json).map_err(|error| format!("{}: {error}", entry.name))?);
    }

    Ok(locales)
}

fn read_data(path: &Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    let label = path.display().to_string();
    let file = std::fs::File::open(path).map_err(|error| format!("{label}: {error}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| format!("{label}: {error}"))?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.contains(DATA))
        .map(std::borrow::Cow::into_owned)
        .collect();
    let mut read = |wanted: &dyn Fn(&str) -> bool| -> Result<Vec<u8>, String> {
        let name = names
            .iter()
            .find(|name| wanted(name.rsplit('/').next().unwrap_or_default()))
            .ok_or_else(|| format!("{label} has no Phoenix strings data"))?
            .clone();
        let mut contents = Vec::new();
        archive
            .by_name(&name)
            .map_err(|error| error.to_string())?
            .read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(contents)
    };
    let pack = read(&|file| file == PACK)?;
    let dictionary = read(&|file| file.starts_with(DICTIONARY_PREFIX) && file.ends_with(".zdict"))?;

    Ok((pack, dictionary))
}

pub fn listing(locales: &Locales) -> String {
    let mut out = String::from("export const DISCORD_LOCALES = [\n");

    for locale in locales.keys() {
        out.push_str(&format!("\t'{locale}',\n"));
    }

    out.push_str("] as const;\n\nexport type DiscordLocale = (typeof DISCORD_LOCALES)[number];\n");
    out
}

fn write(locales: &Locales) -> Result<(), String> {
    let root = repo::path(&PUBLIC);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;

    for (locale, strings) in locales {
        let mut text = serde_json::to_string_pretty(strings).map_err(|error| error.to_string())?;
        text.push('\n');
        std::fs::write(root.join(format!("{locale}.json")), text)
            .map_err(|error| error.to_string())?;
    }

    let listing_path = repo::path(&LISTING);
    if let Some(parent) = listing_path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    std::fs::write(listing_path, listing(locales)).map_err(|error| error.to_string())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("discord-strings")
        .string("ipa", "")
        .parse(arguments)?;
    let ipa = flags.get("ipa");

    if ipa.is_empty() {
        return Err("usage: astral discord-strings --ipa <Discord.ipa>".into());
    }

    let (pack, dictionary) = read_data(Path::new(&ipa))?;
    let locales = unpack(&pack, &dictionary)?;
    write(&locales)?;
    println!(
        "wrote {} locales, {} to {} strings each",
        locales.len(),
        locales.values().map(BTreeMap::len).min().unwrap_or(0),
        locales.values().map(BTreeMap::len).max().unwrap_or(0)
    );

    Ok(())
}
