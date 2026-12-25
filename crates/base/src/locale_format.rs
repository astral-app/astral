use std::sync::atomic::{AtomicU8, Ordering};

use icu_calendar::Iso;
use icu_datetime::fieldsets::YMD;
use icu_datetime::input::{Date, DateTime, Time};
use icu_datetime::options::Length;
use icu_datetime::{DateTimeFormatter, DateTimeFormatterPreferences};
use icu_decimal::input::Decimal;
use icu_decimal::{DecimalFormatter, DecimalFormatterPreferences};
use icu_locale_core::Locale;
use icu_locale_core::preferences::extensions::unicode::keywords::HourCycle;
use icu_plurals::{PluralCategory, PluralRules, PluralRulesPreferences};

const MAX_FRACTION_DIGITS: usize = 20;
const DEFAULT_FRACTION_DIGITS: usize = 3;
const MILLISECONDS_PER_SECOND: i64 = 1000;
const FIRST_CALENDAR_YEAR: i32 = 1900;
const FIRST_CALENDAR_MONTH: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateLength {
    Short,
    Medium,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayClock {
    TwelveHours,
    TwentyFourHours,
}

const CLOCK_UNKNOWN: u8 = 0;
const CLOCK_TWELVE_HOURS: u8 = 1;
const CLOCK_TWENTY_FOUR_HOURS: u8 = 2;

static PHONE_CLOCK: AtomicU8 = AtomicU8::new(CLOCK_UNKNOWN);

/// Remembers whether the phone's settings ask for a 12-hour or a 24-hour clock.
pub fn set_phone_clock(clock: DayClock) {
    let stored = match clock {
        DayClock::TwelveHours => CLOCK_TWELVE_HOURS,
        DayClock::TwentyFourHours => CLOCK_TWENTY_FOUR_HOURS,
    };

    PHONE_CLOCK.store(stored, Ordering::Relaxed);
}

/// The clock the phone asked for, or none before it was read.
pub fn phone_clock() -> Option<DayClock> {
    match PHONE_CLOCK.load(Ordering::Relaxed) {
        CLOCK_TWELVE_HOURS => Some(DayClock::TwelveHours),
        CLOCK_TWENTY_FOUR_HOURS => Some(DayClock::TwentyFourHours),
        _ => None,
    }
}

impl From<DayClock> for HourCycle {
    fn from(clock: DayClock) -> Self {
        match clock {
            DayClock::TwelveHours => HourCycle::Clock12,
            DayClock::TwentyFourHours => HourCycle::Clock24,
        }
    }
}

pub(crate) fn locale(tag: &str) -> Locale {
    Locale::try_from_str(&tag.replace('_', "-")).unwrap_or(icu_locale_core::locale!("en"))
}

pub fn plural_category(tag: &str, count: f64) -> &'static str {
    let Ok(rules) = PluralRules::try_new_cardinal(PluralRulesPreferences::from(&locale(tag)))
    else {
        return "other";
    };

    let Some(decimal) = decimal(count, None) else {
        return "other";
    };

    match rules.category_for(&decimal) {
        PluralCategory::Zero => "zero",
        PluralCategory::One => "one",
        PluralCategory::Two => "two",
        PluralCategory::Few => "few",
        PluralCategory::Many => "many",
        PluralCategory::Other => "other",
    }
}

fn decimal(value: f64, fraction_digits: Option<usize>) -> Option<Decimal> {
    if !value.is_finite() {
        return None;
    }

    let text = match fraction_digits {
        Some(digits) => format!("{value:.*}", digits.min(MAX_FRACTION_DIGITS)),
        None if value.fract() == 0.0 => format!("{value:.0}"),
        None => {
            let rounded = format!("{value:.DEFAULT_FRACTION_DIGITS$}");
            rounded
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        }
    };

    Decimal::try_from_str(&text).ok()
}

pub fn format_number(tag: &str, value: f64, fraction_digits: Option<usize>) -> Option<String> {
    let number = decimal(value, fraction_digits)?;
    let preferences = DecimalFormatterPreferences::from(&locale(tag));
    let formatter = DecimalFormatter::try_new(preferences, Default::default()).ok()?;

    Some(formatter.format(&number).to_string())
}

fn local_time(milliseconds: i64) -> Option<libc::tm> {
    let seconds = libc::time_t::try_from(milliseconds.div_euclid(MILLISECONDS_PER_SECOND)).ok()?;
    let mut parts: libc::tm = unsafe { std::mem::zeroed() };
    let converted = unsafe { libc::localtime_r(&seconds, &mut parts) };

    (!converted.is_null()).then_some(parts)
}

fn local_date_time(milliseconds: i64) -> Option<DateTime<Iso>> {
    let parts = local_time(milliseconds)?;
    let year = FIRST_CALENDAR_YEAR + parts.tm_year;
    let month = u8::try_from(parts.tm_mon).ok()? + FIRST_CALENDAR_MONTH;
    let day = u8::try_from(parts.tm_mday).ok()?;
    let date = Date::try_new_iso(year, month, day).ok()?;
    let time = Time::try_new(
        u8::try_from(parts.tm_hour).ok()?,
        u8::try_from(parts.tm_min).ok()?,
        u8::try_from(parts.tm_sec).ok()?,
        0,
    )
    .ok()?;

    Some(DateTime { date, time })
}

pub fn format_date(
    tag: &str,
    milliseconds: i64,
    length: DateLength,
    with_time: bool,
    clock: Option<DayClock>,
) -> Option<String> {
    let moment = local_date_time(milliseconds)?;
    let mut preferences = DateTimeFormatterPreferences::from(&locale(tag));

    if let Some(clock) = clock {
        preferences.hour_cycle = Some(clock.into());
    }

    let date = YMD::for_length(match length {
        DateLength::Short => Length::Short,
        DateLength::Medium => Length::Medium,
        DateLength::Long => Length::Long,
    });

    if with_time {
        let formatter = DateTimeFormatter::try_new(preferences, date.with_time_hm()).ok()?;
        return Some(formatter.format(&moment).to_string());
    }

    let formatter = DateTimeFormatter::try_new(preferences, date).ok()?;
    Some(formatter.format(&moment.date).to_string())
}
