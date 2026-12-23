use std::io::Read;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{LazyLock, Mutex};

use flate2::read::ZlibDecoder;

use crate::locale::{best_locale, fill_placeholders};
use crate::pseudo_locale::{PSEUDO_LOCALE, pseudo_localize};

type Table = Vec<&'static str>;

const ENGLISH: &str = "en-US";
const SEPARATOR: char = '\0';

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

static KEY_TABLE: LazyLock<&'static Table> = LazyLock::new(|| unpack(KEYS));

static ENGLISH_TABLE: LazyLock<&'static Table> =
    LazyLock::new(|| unpack(source_of(ENGLISH).unwrap_or_default()));

static PSEUDO_TABLE: LazyLock<&'static Table> = LazyLock::new(|| {
    let table: Table = ENGLISH_TABLE
        .iter()
        .map(|text| &*pseudo_localize(text).leak())
        .collect();

    Box::leak(Box::new(table))
});

static PARSED: Mutex<Vec<(&'static str, &'static Table)>> = Mutex::new(Vec::new());
static CHOSEN: AtomicPtr<Table> = AtomicPtr::new(core::ptr::null_mut());

fn source_of(locale: &str) -> Option<&'static [u8]> {
    LOCALES
        .iter()
        .find(|(name, _)| *name == locale)
        .map(|(_, source)| *source)
}

fn unpack(source: &[u8]) -> &'static Table {
    let mut text = String::new();

    if let Err(error) = ZlibDecoder::new(source).read_to_string(&mut text) {
        eprintln!("Failed to unpack a language: {error}");
    }

    let text: &'static str = text.leak();
    Box::leak(Box::new(text.split(SEPARATOR).collect()))
}

fn text_in(table: &Table, key: &str) -> Option<&'static str> {
    let index = KEY_TABLE.binary_search(&key).ok()?;

    table.get(index).copied().filter(|text| !text.is_empty())
}

fn table_for(locale: &'static str) -> Option<&'static Table> {
    let mut parsed = PARSED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if let Some((_, table)) = parsed.iter().find(|(name, _)| *name == locale) {
        return Some(table);
    }

    let table = unpack(source_of(locale)?);
    parsed.push((locale, table));

    Some(table)
}

pub fn locales() -> Vec<String> {
    LOCALES.iter().map(|(name, _)| (*name).to_owned()).collect()
}

fn store(table: &'static Table) {
    CHOSEN.store(core::ptr::from_ref(table).cast_mut(), Ordering::Release);
}

pub fn choose(preferred: &[String]) -> Option<&'static str> {
    if preferred
        .first()
        .is_some_and(|locale| locale == PSEUDO_LOCALE)
    {
        store(*PSEUDO_TABLE);
        return Some(PSEUDO_LOCALE);
    }

    let locale = best_locale(&locales(), preferred)?;
    let name = LOCALES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| *name == locale)?;
    let chosen = table_for(name).map_or(core::ptr::null_mut(), |table| {
        core::ptr::from_ref(table).cast_mut()
    });
    CHOSEN.store(chosen, Ordering::Release);

    Some(name)
}

pub fn tr(key: &'static str) -> &'static str {
    let chosen = unsafe { CHOSEN.load(Ordering::Acquire).as_ref() };

    chosen
        .and_then(|table| text_in(table, key))
        .or_else(|| text_in(&ENGLISH_TABLE, key))
        .unwrap_or(key)
}

pub fn tr_with(key: &'static str, values: &[(&str, String)]) -> String {
    let values: Vec<(String, String)> = values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect();

    fill_placeholders(tr(key), &values)
}
