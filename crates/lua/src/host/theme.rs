use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use serde_json::Value;

use super::api::Outcome;
use super::platform_call::Call;
use super::{Platform, platform};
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
    match platform(Call::Screen) {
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

fn is_dark(color: u32) -> bool {
    let [blue, green, red, _] = color.to_le_bytes();
    u32::from(red) + u32::from(green) + u32::from(blue) < 3 * 0x80
}

/// The scheme an element on screen is drawn with. Background gradients and servers with a theme of their own
/// draw dark over a light setting, and the other way round.
pub fn drawn_scheme(setting: &'static str, background: Option<u32>) -> &'static str {
    match background.map(is_dark) {
        Some(true) if setting == "light" => "dark",
        Some(false) if setting != "light" => "light",
        _ => setting,
    }
}

fn background_of(identifier: &str) -> Option<u32> {
    let (node, _) = crate::wire::children::identified(identifier, false).pop()?;
    crate::wire::insert::discord_colors(node).map(|(background, _)| background)
}

pub fn theme(lua: &mut Lua) -> Outcome {
    let drawn = super::api::optional_text(lua, 1)
        .as_deref()
        .and_then(background_of);
    let appearance = appearance();
    let setting = current_setting();
    let scheme = drawn_scheme(scheme_of(setting, &appearance), drawn);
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
