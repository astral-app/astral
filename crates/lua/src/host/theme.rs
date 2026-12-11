use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::Value;

use super::api::Outcome;
use super::{Platform, platform as platform_call};
use crate::handle::Lua;

pub const THEME_PATH: [u32; 2] = [13, 1];
const SCHEMES: [&str; 4] = ["dark", "light", "ash", "onyx"];
const RGB_DIGITS: usize = 6;
const RGBA_DIGITS: usize = 8;

type Tokens = BTreeMap<String, u32>;

static RESOURCES: Mutex<String> = Mutex::new(String::new());
static PALETTES: OnceLock<Option<(toml::Table, toml::Table)>> = OnceLock::new();

pub fn set_resource_directory(path: &str) {
    path.clone_into(&mut RESOURCES.lock().unwrap_or_else(PoisonError::into_inner));
}

fn colors(file: &str) -> Option<toml::Table> {
    let directory = RESOURCES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let text = std::fs::read_to_string(format!("{directory}/palettes/{file}")).ok()?;
    let mut parsed: toml::Table = toml::from_str(&text).ok()?;

    match parsed.remove("colors") {
        Some(toml::Value::Table(colors)) => Some(colors),
        _ => None,
    }
}

fn palettes() -> Option<&'static (toml::Table, toml::Table)> {
    PALETTES
        .get_or_init(|| {
            Some((
                colors("discord-raw.toml")?,
                colors("discord-semantic.toml")?,
            ))
        })
        .as_ref()
}

pub fn hex_color(hex: &str) -> Option<u32> {
    let digits = hex.strip_prefix('#').unwrap_or(hex);

    match digits.len() {
        RGB_DIGITS => u32::from_str_radix(digits, 16)
            .ok()
            .map(|rgb| 0xFF00_0000 | rgb),
        RGBA_DIGITS => u32::from_str_radix(digits, 16)
            .ok()
            .map(|rgba| (rgba >> 8) | ((rgba & 0xFF) << 24)),
        _ => None,
    }
}

pub fn resolve(raw: &toml::Table, semantic: &toml::Table, scheme: &str) -> Tokens {
    semantic
        .iter()
        .filter_map(|(name, entry)| {
            let pair = entry.get(scheme)?.as_array()?;
            let base = hex_color(raw.get(pair.first()?.as_str()?)?.as_str()?)?;
            let opacity = pair.get(1).and_then(|value| {
                value
                    .as_float()
                    .or_else(|| value.as_integer().map(|whole| whole as f64))
            })?;
            let alpha = (f64::from(base >> 24) * opacity.clamp(0.0, 1.0)).round() as u32;

            Some((name.clone(), (base & 0x00FF_FFFF) | (alpha << 24)))
        })
        .collect()
}

pub fn scheme_of(setting: Option<u64>, appearance: &str) -> &'static str {
    match setting {
        Some(1) => "dark",
        Some(2) => "light",
        Some(3) => "ash",
        Some(4) => "onyx",
        _ if appearance == "light" => "light",
        _ => "dark",
    }
}

fn appearance() -> String {
    match platform_call("screen", &serde_json::json!([])) {
        Platform::Value(screen) => screen
            .get("appearance")
            .and_then(Value::as_str)
            .unwrap_or("dark")
            .to_owned(),
        _ => "dark".to_owned(),
    }
}

pub fn current_setting() -> Option<u64> {
    crate::discord::settings_override::current_varint(&THEME_PATH)
}

pub fn theme(lua: &mut Lua) -> Outcome {
    let appearance = appearance();
    let setting = current_setting();
    let scheme = scheme_of(setting, &appearance);
    let tokens = palettes().map(|(raw, semantic)| resolve(raw, semantic, scheme));

    lua.create_table(0, 4);
    lua.push_str(scheme);
    lua.set_field(-2, "scheme");
    lua.push_str(&appearance);
    lua.set_field(-2, "appearance");
    lua.push_bool(setting.is_none_or(|value| !(1..=SCHEMES.len() as u64).contains(&value)));
    lua.set_field(-2, "follows_system");
    lua.create_table(0, tokens.as_ref().map_or(0, BTreeMap::len) as i32);

    for (name, color) in tokens.iter().flatten() {
        lua.push_integer(i64::from(*color));
        lua.set_field(-2, name);
    }

    lua.set_field(-2, "tokens");

    Ok(1)
}
