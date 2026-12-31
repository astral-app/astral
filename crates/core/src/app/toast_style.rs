use astral_lint::reading_time::reading_ms;
use serde_json::{Value, json};

use super::state::app;

const STORE: &str = "astral";
pub const POSITION: &str = "toast-position";
pub const DURATION: &str = "toast-duration";
pub const LIMIT: &str = "toast-limit";
pub const FOLLOWS_THEME: &str = "toast-follows-theme";
pub const ADDON_CHOOSES: &str = "addon";
pub const POSITIONS: [&str; 3] = [ADDON_CHOOSES, "top", "bottom"];
pub const DURATIONS: [&str; 4] = ["3000", "5000", "8000", "12000"];
pub const LIMITS: [&str; 5] = ["1", "2", "3", "4", "6"];
const DEFAULT_DURATION: &str = "5000";
const DEFAULT_LIMIT: &str = "4";
const LEAST_CONTRAST: u32 = 0x180;
const CARD_ALPHA: u32 = 0xF2;
const CARD_LIFT: u32 = 8;
const CONTENT_FADE: u32 = 28;
const FILL_ALPHA: u32 = 0x33;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub card: u32,
    pub title: u32,
    pub content: u32,
    pub fill: u32,
}

impl Palette {
    pub const DARK: Palette = Palette {
        card: 0xF21E_1F22,
        title: 0xFFF2_F3F5,
        content: 0xFFB5_BAC1,
        fill: 0x33FF_FFFF,
    };
}

fn chosen(key: &str, allowed: &[&'static str], fallback: &'static str) -> &'static str {
    let saved = app().map_or_else(String::new, |current| current.text(STORE, key, fallback));

    allowed
        .iter()
        .find(|option| **option == saved)
        .copied()
        .unwrap_or(fallback)
}

pub fn position() -> &'static str {
    chosen(POSITION, &POSITIONS, ADDON_CHOOSES)
}

pub fn duration_choice() -> &'static str {
    chosen(DURATION, &DURATIONS, DEFAULT_DURATION)
}

pub fn limit_choice() -> &'static str {
    chosen(LIMIT, &LIMITS, DEFAULT_LIMIT)
}

pub fn duration() -> u64 {
    duration_choice().parse().unwrap_or_default()
}

/// How long a message with this text stays: as long as the user chose, or longer when it takes longer to read.
pub fn duration_for(text: &str) -> u64 {
    duration().max(reading_ms(text))
}

pub fn limit() -> usize {
    limit_choice().parse().unwrap_or(1)
}

pub fn follows_theme() -> bool {
    app().is_none_or(|current| current.flag(STORE, FOLLOWS_THEME, true))
}

/// The message with the place the user chose, or the one its addon asked for when that is up to addons.
pub fn placed(spec: &Value) -> Value {
    let mut placed = spec.clone();
    let position = position();

    if position != ADDON_CHOOSES && placed.is_object() {
        placed["position"] = json!(position);
    }

    placed
}

fn channels(color: u32) -> [u32; 3] {
    [16, 8, 0].map(|shift| color >> shift & 0xFF)
}

fn blend(color: u32, other: u32, percent: u32) -> u32 {
    channels(color)
        .into_iter()
        .zip(channels(other))
        .fold(0, |blended, (from, to)| {
            (blended << 8) | ((from * (100 - percent) + to * percent) / 100)
        })
}

fn with_alpha(color: u32, alpha: u32) -> u32 {
    alpha << 24 | color & 0xFF_FFFF
}

/// Colours a message like the screen under it, unless its text would be hard to read there.
pub fn palette_from(surface: u32, text: u32) -> Palette {
    let contrast: u32 = channels(surface)
        .into_iter()
        .zip(channels(text))
        .map(|(surface, text)| surface.abs_diff(text))
        .sum();

    if contrast < LEAST_CONTRAST {
        return Palette::DARK;
    }

    Palette {
        card: with_alpha(blend(surface, text, CARD_LIFT), CARD_ALPHA),
        title: with_alpha(text, 0xFF),
        content: with_alpha(blend(text, surface, CONTENT_FADE), 0xFF),
        fill: with_alpha(text, FILL_ALPHA),
    }
}

pub fn palette(root: i32) -> Palette {
    follows_theme()
        .then_some(root)
        .and_then(crate::wire::insert::discord_colors)
        .map_or(Palette::DARK, |(surface, text)| palette_from(surface, text))
}
