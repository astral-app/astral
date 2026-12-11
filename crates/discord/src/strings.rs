use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

const MAGIC: &[u8; 4] = b"LDP1";
const MAXIMUM_ENTRY: usize = 16 << 20;
const ARCHIVE_DATA: &str = "assets/data/";
const DICTIONARY_PREFIX: &str = "zstd-dict-";
const ENGLISH_FALLBACK: &str = "en-GB";

pub struct Entry {
    pub name: String,
    pub offset: usize,
    pub size: usize,
}

pub type Messages = BTreeMap<String, String>;

pub type Locales = BTreeMap<String, Messages>;

#[derive(Clone)]
pub enum Source {
    Pack { pack: PathBuf, data: PathBuf },
    Archive(PathBuf),
}

type Table = Arc<HashMap<String, String>>;

struct State {
    source: Option<Source>,
    loaded: BTreeMap<String, Option<Table>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    source: None,
    loaded: BTreeMap::new(),
});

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
    let mut found = Vec::with_capacity(count.min(4096));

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

pub fn messages(json: &[u8]) -> Result<Messages, String> {
    let value: serde_json::Value =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let object = value
        .as_object()
        .ok_or("a strings module is not an object")?;

    Ok(object
        .iter()
        .filter(|(key, _)| !key.contains('#'))
        .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
        .collect())
}

fn decompress(
    decompressor: &mut zstd::bulk::Decompressor<'_>,
    name: &str,
    frame: &[u8],
) -> Result<Messages, String> {
    let json = decompressor
        .decompress(frame, MAXIMUM_ENTRY)
        .map_err(|error| format!("{name}: {error}"))?;

    messages(&json).map_err(|error| format!("{name}: {error}"))
}

pub fn unpack(pack: &[u8], dictionary: &[u8]) -> Result<Locales, String> {
    let mut decompressor =
        zstd::bulk::Decompressor::with_dictionary(dictionary).map_err(|error| error.to_string())?;
    let mut locales = Locales::new();

    for entry in entries(pack)? {
        let Some((_, locale)) = module_and_locale(&entry.name) else {
            continue;
        };
        let frame = &pack[entry.offset..entry.offset + entry.size];
        locales
            .entry(locale.to_owned())
            .or_default()
            .extend(decompress(&mut decompressor, &entry.name, frame)?);
    }

    Ok(locales)
}

fn pack_locale(pack: &PathBuf, data: &PathBuf, locale: &str) -> Result<Messages, String> {
    let bytes = std::fs::read(pack).map_err(|error| error.to_string())?;
    let dictionary = std::fs::read_dir(data)
        .map_err(|error| error.to_string())?
        .flatten()
        .find(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with(DICTIONARY_PREFIX) && name.ends_with(".zdict")
        })
        .ok_or("no strings dictionary")
        .and_then(|entry| {
            std::fs::read(entry.path()).map_err(|_| "unreadable strings dictionary")
        })?;
    let mut decompressor = zstd::bulk::Decompressor::with_dictionary(&dictionary)
        .map_err(|error| error.to_string())?;
    let mut found = Messages::new();

    for entry in entries(&bytes)? {
        if module_and_locale(&entry.name).is_some_and(|(_, wanted)| wanted == locale) {
            let frame = &bytes[entry.offset..entry.offset + entry.size];
            found.extend(decompress(&mut decompressor, &entry.name, frame)?);
        }
    }

    Ok(found)
}

fn archive_locale(path: &PathBuf, locale: &str) -> Result<Messages, String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|name| name.starts_with(ARCHIVE_DATA))
        .map(std::borrow::Cow::into_owned)
        .collect();
    let mut read = |name: &str| -> Result<Vec<u8>, String> {
        let mut contents = Vec::new();
        archive
            .by_name(name)
            .map_err(|error| error.to_string())?
            .read_to_end(&mut contents)
            .map_err(|error| error.to_string())?;
        Ok(contents)
    };
    let dictionary_name = names
        .iter()
        .find(|name| {
            let file = name.rsplit('/').next().unwrap_or_default();
            file.starts_with(DICTIONARY_PREFIX) && file.ends_with(".zdict")
        })
        .ok_or("no strings dictionary")?;
    let dictionary = read(dictionary_name)?;
    let mut decompressor = zstd::bulk::Decompressor::with_dictionary(&dictionary)
        .map_err(|error| error.to_string())?;
    let mut found = Messages::new();

    for name in &names {
        let file = name.rsplit('/').next().unwrap_or_default();

        if module_and_locale(file).is_some_and(|(_, wanted)| wanted == locale) {
            let frame = read(name)?;
            found.extend(decompress(&mut decompressor, file, &frame)?);
        }
    }

    Ok(found)
}

fn load(source: &Source, locale: &str) -> Option<Table> {
    let messages = match source {
        Source::Pack { pack, data } => pack_locale(pack, data, locale),
        Source::Archive(path) => archive_locale(path, locale),
    }
    .ok()?;

    (!messages.is_empty()).then(|| Arc::new(messages.into_iter().collect()))
}

pub fn set_source(source: Source) {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    state.source = Some(source);
    state.loaded.clear();
}

fn table(locale: &str) -> Option<Table> {
    let source = {
        let state = STATE.lock().unwrap_or_else(PoisonError::into_inner);

        if let Some(loaded) = state.loaded.get(locale) {
            return loaded.clone();
        }

        state.source.clone()?
    };
    let loaded = load(&source, locale);
    STATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .loaded
        .insert(locale.to_owned(), loaded.clone());

    loaded
}

fn candidates(preferred: &[String]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();

    for locale in preferred {
        found.push(locale.clone());

        if let Some((language, _)) = locale.split_once('-') {
            found.push(language.to_owned());
        }
    }

    found.push(ENGLISH_FALLBACK.to_owned());
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|locale| seen.insert(locale.clone()));
    found
}

pub fn lookup(preferred: &[String], key: &str) -> Option<String> {
    candidates(preferred)
        .iter()
        .filter_map(|candidate| table(candidate))
        .find_map(|table| table.get(key).cloned())
}
