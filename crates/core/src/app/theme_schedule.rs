use serde_json::Value;

use super::state::App;
use super::theme;

const STORE: &str = "astral";
const ENABLED: &str = "theme-schedule";
const DAY_THEME: &str = "theme-day";
const NIGHT_THEME: &str = "theme-night";
pub const DAY_STARTS: u32 = 7 * 60;
pub const NIGHT_STARTS: u32 = 19 * 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Period {
    Day,
    Night,
}

pub fn period_at(minute_of_day: u32) -> Period {
    if (DAY_STARTS..NIGHT_STARTS).contains(&minute_of_day) {
        Period::Day
    } else {
        Period::Night
    }
}

fn period_key(period: Period) -> &'static str {
    match period {
        Period::Day => DAY_THEME,
        Period::Night => NIGHT_THEME,
    }
}

fn minute_of_day() -> u32 {
    let now = unsafe { libc::time(core::ptr::null_mut()) };
    let mut parts: libc::tm = unsafe { core::mem::zeroed() };
    unsafe { libc::localtime_r(&now, &mut parts) };

    u32::try_from(parts.tm_hour * 60 + parts.tm_min).unwrap_or(0)
}

pub fn enabled(current: &App) -> bool {
    current.flag(STORE, ENABLED, false)
}

pub fn set_enabled(current: &App, on: bool) {
    current.set(STORE, ENABLED, Value::Bool(on));

    if on {
        let active = theme::active(current);
        current.set(STORE, DAY_THEME, Value::String(active.clone()));
        current.set(STORE, NIGHT_THEME, Value::String(active));
    }
}

pub fn remember(current: &App, identifier: &str) {
    if enabled(current) {
        let key = period_key(period_at(minute_of_day()));
        current.set(STORE, key, Value::String(identifier.to_owned()));
    }
}

pub fn scheduled(current: &App) -> Option<String> {
    if !enabled(current) {
        return None;
    }

    let wanted = current.text(STORE, period_key(period_at(minute_of_day())), "");

    Some(wanted).filter(|wanted| !wanted.is_empty() && *wanted != theme::active(current))
}

pub fn follow(current: &App) {
    if let Some(wanted) = scheduled(current) {
        theme::apply(current, &wanted);
    }
}
