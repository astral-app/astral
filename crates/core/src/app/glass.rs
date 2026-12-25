use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::host::{self, Request};
use super::state::App;
use super::theme;
use crate::lua::host::theme_elements;

const STORE: &str = "astral";
const ENABLED: &str = "liquid-glass";
const REGULAR: &str = "regular";
const CLEAR: &str = "clear";
const TAB_BAR: &str = "you-bar-card";
const NARROWEST_BAR: f64 = 0.5;
const TALLEST_BAR: f64 = 0.35;

static AVAILABLE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Off,
    Regular,
    Clear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glass {
    pub style: Style,
    pub tint: u32,
}

#[derive(Clone, Copy)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What a theme's `[glass]` asks for, or plain glass when only the switch is on.
pub fn wanted(style: &Value, enabled: bool) -> Glass {
    let chosen = &style["glass"];
    let tint = chosen["tint"]
        .as_u64()
        .and_then(|tint| u32::try_from(tint).ok())
        .unwrap_or(0);

    let style = match chosen["style"].as_str() {
        Some(REGULAR) => Style::Regular,
        Some(CLEAR) => Style::Clear,
        _ if enabled || tint != 0 => Style::Regular,
        _ => Style::Off,
    };

    Glass { style, tint }
}

/// Whether a blurred view floats low on the screen like a bar, and isn't a header or a whole page.
pub fn is_bar(view: Area, screen: Area) -> bool {
    let is_bar_sized = view.height > 0.0
        && view.width >= screen.width * NARROWEST_BAR
        && view.height <= screen.height * TALLEST_BAR;
    let middle = view.y + view.height / 2.0;

    is_bar_sized && middle >= screen.height / 2.0 && middle <= screen.height
}

pub fn is_available() -> bool {
    AVAILABLE.load(Ordering::Acquire)
}

pub fn is_enabled(current: &App) -> bool {
    current.flag(STORE, ENABLED, false)
}

pub fn set_enabled(current: &App, on: bool) {
    current.set(STORE, ENABLED, Value::Bool(on));
    theme::apply(current, &theme::active(current));
}

/// Hands the look to the phone, which says whether it has real glass, and frosts the tab bar with it.
pub fn follow_theme(current: &App, style: &mut Value) {
    let glass = wanted(style, is_enabled(current));
    let is_available = host::request(Request::SetGlass { glass }).flag();
    let is_shown = is_available && glass.style != Style::Off;
    AVAILABLE.store(is_available, Ordering::Release);
    theme_elements::allow_glass(is_shown);

    if is_shown && let Some(rules) = style["elements"].as_array_mut() {
        rules.insert(0, json!({ "id": TAB_BAR, "exact": true, "glass": true }));
    }
}
