use std::io::Read;

use astral_supply::{
    API, File, INTERNAL_ADDONS, INTRODUCED, InternalAddon, LANGUAGES, Languages, PERMISSIONS,
};

use flate2::read::ZlibDecoder;

const KEYS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/keys.z"));
const NAMES: &[&str] = include!(concat!(env!("OUT_DIR"), "/names.rs"));
const TEXTS: &[File] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));
const API_DESCRIPTION: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/astral.lua.z"));
const ADDONS: &[InternalAddon] = include!(concat!(env!("OUT_DIR"), "/internal_addons.rs"));

fn unpack(packed: &[u8]) -> String {
    let mut text = String::new();

    if let Err(error) = ZlibDecoder::new(packed).read_to_string(&mut text) {
        eprintln!("Failed to unpack one of astral's texts: {error}");
    }

    text
}

fn keys() -> String {
    unpack(KEYS)
}

fn texts(locale: &str) -> Option<String> {
    TEXTS
        .iter()
        .find(|(name, _)| *name == locale)
        .map(|(_, packed)| unpack(packed))
}

fn api() -> String {
    unpack(API_DESCRIPTION)
}

/// What the phone apps need. Every program calls this or `give_to_tools` before anything else.
pub fn give_to_app() {
    LANGUAGES.give(Languages {
        names: NAMES,
        keys,
        texts,
    });
    INTERNAL_ADDONS.give(ADDONS);
    API.give(api);
}

/// Also what checks an addon while it is written.
pub fn give_to_tools() {
    give_to_app();
    PERMISSIONS.give(include_str!("../../../packages/sdk/permissions.toml"));
    INTRODUCED.give(include_str!("../../../packages/sdk/introduced.toml"));
}
