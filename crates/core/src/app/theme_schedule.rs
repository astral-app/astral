use std::sync::atomic::{AtomicU8, Ordering};

use serde_json::Value;

use super::daylight::{self, Daylight};
use super::own_themes;
use super::state::App;
use super::theme;

const STORE: &str = "astral";
const ENABLED: &str = "theme-schedule";
const DAY_THEME: &str = "theme-day";
const NIGHT_THEME: &str = "theme-night";
const FOLLOW_SYSTEM: &str = "theme-follow-system";
const FOLLOW_SUN: &str = "theme-follow-sun";
const APPEARANCE_UNKNOWN: u8 = 0;
const APPEARANCE_LIGHT: u8 = 1;
const APPEARANCE_DARK: u8 = 2;

static SYSTEM_APPEARANCE: AtomicU8 = AtomicU8::new(APPEARANCE_UNKNOWN);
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

pub fn period_for(minute_of_day: u32, follow_system: bool, system_dark: Option<bool>) -> Period {
    period_with_daylight(minute_of_day, follow_system, system_dark, None)
}

pub fn period_with_daylight(
    minute_of_day: u32,
    follow_system: bool,
    system_dark: Option<bool>,
    daylight: Option<Daylight>,
) -> Period {
    match (system_dark.filter(|_| follow_system), daylight) {
        (Some(false), _) => Period::Day,
        (None, Some(daylight)) if daylight.is_day(minute_of_day) => Period::Day,
        (Some(true), _) | (None, Some(_)) => Period::Night,
        (None, None) => period_at(minute_of_day),
    }
}

fn system_dark() -> Option<bool> {
    match SYSTEM_APPEARANCE.load(Ordering::Acquire) {
        APPEARANCE_DARK => Some(true),
        APPEARANCE_LIGHT => Some(false),
        _ => None,
    }
}

fn current_period(current: &App) -> Period {
    let now = local_time();
    let daylight = current
        .flag(STORE, FOLLOW_SUN, false)
        .then(|| todays_daylight(&now))
        .flatten();

    period_with_daylight(
        u32::try_from(now.tm_hour * 60 + now.tm_min).unwrap_or(0),
        current.flag(STORE, FOLLOW_SYSTEM, false),
        system_dark(),
        daylight,
    )
}

fn todays_daylight(now: &libc::tm) -> Option<Daylight> {
    let (latitude, longitude) = daylight::zone_coordinates(&daylight::local_zone()?)?;

    daylight::daylight(
        u32::try_from(now.tm_yday).unwrap_or(0),
        latitude,
        longitude,
        utc_offset_seconds(now) / 60,
    )
}

#[cfg(target_os = "wasi")]
fn utc_offset_seconds(now: &libc::tm) -> i64 {
    i64::from(now.__tm_gmtoff as i32)
}

#[cfg(not(target_os = "wasi"))]
fn utc_offset_seconds(now: &libc::tm) -> i64 {
    i64::from(now.tm_gmtoff as i32)
}

pub fn follows_sun(current: &App) -> bool {
    current.flag(STORE, FOLLOW_SUN, false)
}

pub fn set_follows_sun(current: &App, on: bool) {
    current.set(STORE, FOLLOW_SUN, Value::Bool(on));
    follow(current);
}

pub fn follows_system(current: &App) -> bool {
    current.flag(STORE, FOLLOW_SYSTEM, false)
}

pub fn set_follows_system(current: &App, on: bool) {
    current.set(STORE, FOLLOW_SYSTEM, Value::Bool(on));
    follow(current);
}

pub fn system_appearance_changed(dark: bool) {
    let stored = if dark {
        APPEARANCE_DARK
    } else {
        APPEARANCE_LIGHT
    };

    if SYSTEM_APPEARANCE.swap(stored, Ordering::AcqRel) != stored
        && let Some(current) = super::state::app()
    {
        follow(current);
    }
}

fn period_key(period: Period) -> &'static str {
    match period {
        Period::Day => DAY_THEME,
        Period::Night => NIGHT_THEME,
    }
}

fn local_time() -> libc::tm {
    let now = unsafe { libc::time(core::ptr::null_mut()) };
    let mut parts: libc::tm = unsafe { core::mem::zeroed() };
    unsafe { libc::localtime_r(&now, &mut parts) };

    parts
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
        let key = period_key(current_period(current));
        current.set(STORE, key, Value::String(identifier.to_owned()));
    }
}

/// Puts Discord's own theme where the schedule named one that is gone.
pub fn forget(current: &App, identifier: &str) {
    for period in [Period::Day, Period::Night] {
        let key = period_key(period);

        if current.text(STORE, key, "") == identifier {
            current.set(STORE, key, Value::String(theme::DEFAULT_THEME.to_owned()));
        }
    }
}

pub fn scheduled(current: &App) -> Option<String> {
    if !enabled(current) {
        return None;
    }

    let wanted = current.text(STORE, period_key(current_period(current)), "");

    Some(wanted)
        .filter(|wanted| !wanted.is_empty() && *wanted != theme::active(current))
        .filter(|wanted| own_themes::listed(current, wanted).is_some())
}

pub fn follow(current: &App) {
    if let Some(wanted) = scheduled(current) {
        theme::apply(current, &wanted);
    }
}
