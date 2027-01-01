use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use super::daylight::{self, Daylight};
use super::own_themes;
use super::state::App;
use super::theme;
use crate::lua::host::exceptions::{self, Exception, Hours, Situation, State};
use crate::support::local_clock;

const STORE: &str = "astral";
const ENABLED: &str = "theme-schedule";
const DAY_THEME: &str = "theme-day";
const NIGHT_THEME: &str = "theme-night";
const FOLLOW_SYSTEM: &str = "theme-follow-system";
const FOLLOW_SUN: &str = "theme-follow-sun";

static AWAITED_CHANGE: AtomicU64 = AtomicU64::new(0);

pub const USUAL_DAY: Hours = Hours {
    from: 7 * 60,
    to: 19 * 60,
};

/// The day theme as an exception to the night theme: while the phone is in light mode, or during the day's hours.
pub fn day_exception(
    follow_system: bool,
    system_dark: Option<bool>,
    daylight: Option<Daylight>,
) -> Exception {
    let mut day = Exception::new(json!(DAY_THEME));

    if follow_system && system_dark.is_some() {
        day.state = Some(State::Light);
    } else {
        day.hours = Some(daylight.map_or(USUAL_DAY, |sun| Hours {
            from: sun.sunrise,
            to: sun.sunset,
        }));
    }

    day
}

pub fn is_day(day: &Exception, system_dark: Option<bool>, minute: u32) -> bool {
    let now = Situation {
        dark: system_dark,
        minute,
        ..Situation::default()
    };

    exceptions::winner(core::slice::from_ref(day), &now).is_some()
}

fn day_now(current: &App) -> Exception {
    let daylight = follows_sun(current).then(todays_daylight).flatten();

    day_exception(follows_system(current), exceptions::dark(), daylight)
}

fn current_key(current: &App) -> &'static str {
    let (minute, _) = exceptions::minute_of_day();

    if is_day(&day_now(current), exceptions::dark(), minute) {
        DAY_THEME
    } else {
        NIGHT_THEME
    }
}

/// Switches the theme by itself at the next change while Discord stays open.
pub fn await_change(current: &App) {
    let awaited = AWAITED_CHANGE.fetch_add(1, Ordering::AcqRel) + 1;

    let Some(delay) = enabled(current)
        .then(|| day_now(current).hours)
        .flatten()
        .and_then(|hours| exceptions::time_to_edge(&[hours]))
    else {
        return;
    };

    crate::support::executor::after(delay, move || {
        if AWAITED_CHANGE.load(Ordering::Acquire) == awaited
            && let Some(current) = super::state::app()
        {
            follow(current);
        }
    });
}

pub fn stop_awaiting() {
    AWAITED_CHANGE.fetch_add(1, Ordering::AcqRel);
}

fn todays_daylight() -> Option<Daylight> {
    let now = unsafe { libc::time(core::ptr::null_mut()) };
    let (now, utc_offset_seconds) = local_clock::local_time(now)?;
    let (latitude, longitude) = daylight::zone_coordinates(&daylight::local_zone()?)?;

    daylight::daylight(
        u32::try_from(now.tm_yday).unwrap_or(0),
        latitude,
        longitude,
        utc_offset_seconds / 60,
    )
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
    if exceptions::appearance_changed(dark)
        && let Some(current) = super::state::app()
    {
        follow(current);
    }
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

    await_change(current);
}

pub fn remember(current: &App, identifier: &str) {
    if enabled(current) {
        current.set(
            STORE,
            current_key(current),
            Value::String(identifier.to_owned()),
        );
    }
}

/// Puts Discord's own theme where the schedule named one that is gone.
pub fn forget(current: &App, identifier: &str) {
    for key in [DAY_THEME, NIGHT_THEME] {
        if current.text(STORE, key, "") == identifier {
            current.set(STORE, key, Value::String(theme::DEFAULT_THEME.to_owned()));
        }
    }
}

pub fn scheduled(current: &App) -> Option<String> {
    if !enabled(current) {
        return None;
    }

    let wanted = current.text(STORE, current_key(current), "");

    Some(wanted)
        .filter(|wanted| !wanted.is_empty() && *wanted != theme::active(current))
        .filter(|wanted| own_themes::listed(current, wanted).is_some())
}

pub fn follow(current: &App) {
    if let Some(wanted) = scheduled(current) {
        theme::apply(current, &wanted);
    }

    await_change(current);
}
