use std::cell::RefCell;

use core::ffi::c_int;

use jiff::tz::TimeZone;

use crate::api::Outcome;
use crate::handle::Lua;
use crate::host::api::field_text;
use crate::host::named_zone;
use crate::support::bridge::epoch_ms;
use crate::support::local_clock::{local_time, offset_among};

const SECOND_MS: i64 = 1000;
const MINUTE_MS: i64 = 60 * SECOND_MS;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;
const MONTHS: i64 = 12;
const DAYS_PER_WEEK: i64 = 7;
const LAST_YEAR: i64 = 9999;
const FRACTION_DIGITS: usize = 3;
const DAYS_PER_ERA: i64 = 146_097;
const DAYS_BEFORE_1970: i64 = 719_468;
const THURSDAY: i64 = 3;

thread_local! {
    static TEST_ZONE: RefCell<Vec<(i64, i64)>> = const { RefCell::new(Vec::new()) };
}

/// A date and a time of day as a calendar and a clock show them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub millisecond: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Zone {
    Local,
    Utc,
    Named(TimeZone),
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let from_march = (month + 9) % MONTHS;
    let day_of_year = (153 * from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;

    era * DAYS_PER_ERA + day_of_era - DAYS_BEFORE_1970
}

fn days_in_month(year: i64, month: i64) -> i64 {
    let (next_year, next) = if month == MONTHS {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };

    days_from_civil(next_year, next, 1) - days_from_civil(year, month, 1)
}

impl Civil {
    /// What a clock without a time zone shows `milliseconds` after 1970.
    pub fn at(milliseconds: i64) -> Self {
        let rest = milliseconds.rem_euclid(DAY_MS);
        let days = milliseconds.div_euclid(DAY_MS) + DAYS_BEFORE_1970;
        let era = days.div_euclid(DAYS_PER_ERA);
        let day_of_era = days.rem_euclid(DAYS_PER_ERA);
        let year_of_era =
            (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let from_march = (5 * day_of_year + 2) / 153;
        let month = (from_march + 2) % MONTHS + 1;

        Self {
            year: year_of_era + era * 400 + i64::from(month <= 2),
            month,
            day: day_of_year - (153 * from_march + 2) / 5 + 1,
            hour: rest / HOUR_MS,
            minute: rest % HOUR_MS / MINUTE_MS,
            second: rest % MINUTE_MS / SECOND_MS,
            millisecond: rest % SECOND_MS,
        }
    }

    fn milliseconds(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day) * DAY_MS
            + self.hour * HOUR_MS
            + self.minute * MINUTE_MS
            + self.second * SECOND_MS
            + self.millisecond
    }

    fn exists(&self) -> bool {
        (0..=LAST_YEAR).contains(&self.year)
            && (1..=MONTHS).contains(&self.month)
            && (1..=days_in_month(self.year, self.month)).contains(&self.day)
            && (0..24).contains(&self.hour)
            && (0..60).contains(&self.minute)
            && (0..60).contains(&self.second)
            && (0..SECOND_MS).contains(&self.millisecond)
    }

    fn midnight(self) -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
            ..self
        }
    }
}

fn phone_offset(milliseconds: i64) -> Option<i64> {
    let (_, offset) = local_time(milliseconds.div_euclid(SECOND_MS))?;

    Some(offset * SECOND_MS)
}

impl Zone {
    /// How far the clock in the zone is ahead of UTC at a moment.
    fn offset(&self, milliseconds: i64) -> i64 {
        match self {
            Self::Local => {}
            Self::Utc => return 0,
            Self::Named(zone) => return named_zone::offset_ms(zone, milliseconds),
        }

        let given = TEST_ZONE.with_borrow(|changes| offset_among(changes, milliseconds));

        given.or_else(|| phone_offset(milliseconds)).unwrap_or(0)
    }

    pub fn civil(&self, milliseconds: i64) -> Civil {
        Civil::at(milliseconds + self.offset(milliseconds))
    }

    /// The moment at which the clock shows `civil`: the first one when the clock was set back, and
    /// as much later when it was set forward over it.
    pub fn moment(&self, civil: &Civil) -> i64 {
        let shown = civil.milliseconds();
        let before = self.offset(shown - DAY_MS);
        let after = self.offset(shown + DAY_MS);
        let (first, second) = (shown - before, shown - after);

        if self.offset(first) != before && self.offset(second) == after {
            second
        } else {
            first
        }
    }
}

struct Reader<'t> {
    rest: &'t [u8],
}

impl Reader<'_> {
    fn number(&mut self, shortest: usize, longest: usize) -> Option<i64> {
        let digits = self
            .rest
            .iter()
            .take(longest)
            .take_while(|byte| byte.is_ascii_digit())
            .count();

        if digits < shortest {
            return None;
        }

        let value = self.rest[..digits]
            .iter()
            .fold(0, |value, digit| value * 10 + i64::from(digit - b'0'));
        self.rest = &self.rest[digits..];
        Some(value)
    }

    fn takes(&mut self, wanted: &[u8]) -> bool {
        let found = self
            .rest
            .get(..wanted.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(wanted));

        if found {
            self.rest = &self.rest[wanted.len()..];
        }

        found
    }

    fn after(&mut self, sign: u8, shortest: usize) -> Option<i64> {
        self.takes(&[sign])
            .then(|| self.number(shortest, 2))
            .flatten()
    }

    fn fraction(&mut self) -> Option<i64> {
        if !self.takes(b".") && !self.takes(b",") {
            return Some(0);
        }

        let digits = self
            .rest
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let value = (0..FRACTION_DIGITS).fold(0, |value, index| {
            let digit = self.rest[..digits].get(index).map_or(0, |byte| byte - b'0');
            value * 10 + i64::from(digit)
        });
        self.rest = &self.rest[digits..];
        (digits > 0).then_some(value)
    }

    fn clock(&mut self, civil: &mut Civil) -> Option<()> {
        civil.hour = self.number(1, 2)?;
        civil.minute = self.after(b':', 2)?;

        if self.rest.first() == Some(&b':') {
            civil.second = self.after(b':', 2)?;
            civil.millisecond = self.fraction()?;
        }

        Some(())
    }

    /// What the text says about its time zone: `Z`, `UTC` or `+01:00`.
    fn offset(&mut self) -> Option<Option<i64>> {
        self.takes(b" ");

        if self.rest.is_empty() {
            return Some(None);
        }

        if self.takes(b"UTC") || self.takes(b"GMT") || self.takes(b"Z") {
            return Some(Some(0));
        }

        let sign = if self.takes(b"-") {
            -1
        } else if self.takes(b"+") {
            1
        } else {
            return None;
        };

        let hours = self.number(2, 2)?;
        self.takes(b":");

        let minutes = if self.rest.is_empty() {
            0
        } else {
            self.number(2, 2)?
        };

        (hours < 24 && minutes < 60).then_some(Some(sign * (hours * HOUR_MS + minutes * MINUTE_MS)))
    }
}

/// The moment that a date such as `2026-12-25T18:00:00.000000+00:00` or `2026-12-25 18:00` names.
pub fn parse(text: &str, zone: &Zone) -> Option<i64> {
    let mut reader = Reader {
        rest: text.trim().as_bytes(),
    };

    let mut civil = Civil {
        year: reader.number(4, 4)?,
        month: reader.after(b'-', 1)?,
        day: reader.after(b'-', 1)?,
        hour: 0,
        minute: 0,
        second: 0,
        millisecond: 0,
    };

    let mut offset = None;

    if !reader.rest.is_empty() {
        if !reader.takes(b"T") && !reader.takes(b" ") {
            return None;
        }

        reader.clock(&mut civil)?;
        offset = reader.offset()?;
    }

    if !reader.rest.is_empty() || !civil.exists() {
        return None;
    }

    Some(match offset {
        Some(offset) => civil.milliseconds() - offset,
        None => zone.moment(&civil),
    })
}

/// How much `add` moves a time. Months and days move the date and keep the time of day; the rest is
/// time that passes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Amount {
    pub months: i64,
    pub days: i64,
    pub milliseconds: i64,
}

pub fn add(milliseconds: i64, amount: Amount, zone: &Zone) -> Option<i64> {
    if amount.months == 0 && amount.days == 0 {
        return milliseconds.checked_add(amount.milliseconds);
    }

    let from = zone.civil(milliseconds);
    let month = (from.year * MONTHS + from.month - 1).checked_add(amount.months)?;
    let (year, month) = (month.div_euclid(MONTHS), month.rem_euclid(MONTHS) + 1);

    if !(0..=LAST_YEAR).contains(&year) || amount.days.abs() > LAST_YEAR * 366 {
        return None;
    }

    let turned = Civil {
        year,
        month,
        day: from.day.min(days_in_month(year, month)),
        ..from
    };

    let moved = Civil::at(turned.milliseconds() + amount.days * DAY_MS);

    zone.moment(&moved).checked_add(amount.milliseconds)
}

/// How many days after Monday a day is.
fn weekday(civil: &Civil) -> i64 {
    (days_from_civil(civil.year, civil.month, civil.day) + THURSDAY).rem_euclid(DAYS_PER_WEEK)
}

pub fn start_of(unit: &str, milliseconds: i64, zone: &Zone) -> Option<i64> {
    let civil = zone.civil(milliseconds);
    let today = civil.midnight();

    let start = match unit {
        "minute" => return Some(milliseconds - milliseconds.rem_euclid(MINUTE_MS)),
        "hour" => {
            let into = (civil.minute * 60 + civil.second) * SECOND_MS + civil.millisecond;
            return Some(milliseconds - into);
        }
        "day" => today,
        "week" => Civil::at(today.milliseconds() - weekday(&today) * DAY_MS),
        "month" => Civil { day: 1, ..today },
        "year" => Civil {
            month: 1,
            day: 1,
            ..today
        },
        _ => return None,
    };

    Some(zone.moment(&start))
}

pub fn days_between(from: i64, to: i64, zone: &Zone) -> i64 {
    let day = |moment| zone.civil(moment).midnight().milliseconds() / DAY_MS;

    day(to) - day(from)
}

fn zone_in(lua: &mut Lua, index: c_int) -> Result<Zone, String> {
    if let Some(name) = field_text(lua, index, "zone") {
        return named_zone::find(&name)
            .map(Zone::Named)
            .ok_or_else(|| format!("astral.time: this phone knows no time zone '{name}'"));
    }

    Ok(if lua.table_flag(index, "utc") {
        Zone::Utc
    } else {
        Zone::Local
    })
}

fn moment_or_now(lua: &Lua, index: c_int) -> Result<i64, String> {
    if lua.is_none_or_nil(index) {
        return Ok(epoch_ms());
    }

    lua.check_integer(index)
}

fn give(lua: &mut Lua, moment: Option<i64>) -> Outcome {
    match moment {
        Some(moment) => lua.push_integer(moment),
        None => lua.push_nil(),
    }

    Ok(1)
}

fn whole_field(lua: &mut Lua, index: c_int, name: &str) -> Result<Option<i64>, String> {
    lua.get_field(index, name);
    let is_missing = lua.is_none_or_nil(-1);
    let value = lua.check_integer(-1);
    lua.pop(1);

    if is_missing {
        return Ok(None);
    }

    value
        .map(Some)
        .map_err(|_| format!("astral.time: '{name}' is not a whole number"))
}

fn table_only(lua: &Lua, index: c_int, call: &str) -> Result<(), String> {
    if lua.is_table(index) {
        Ok(())
    } else {
        Err(format!(
            "astral.time.{call}: argument #{index} is not a table"
        ))
    }
}

pub fn time_parse(lua: &mut Lua) -> Outcome {
    let zone = zone_in(lua, 2)?;
    let moment = lua.text(1).and_then(|text| parse(&text, &zone));

    give(lua, moment)
}

pub fn time_parts(lua: &mut Lua) -> Outcome {
    let moment = moment_or_now(lua, 1)?;
    let zone = zone_in(lua, 2)?;
    let civil = zone.civil(moment);
    let day_of_year =
        days_from_civil(civil.year, civil.month, civil.day) - days_from_civil(civil.year, 1, 1) + 1;

    let fields = [
        ("year", civil.year),
        ("month", civil.month),
        ("day", civil.day),
        ("hour", civil.hour),
        ("minute", civil.minute),
        ("second", civil.second),
        ("millisecond", civil.millisecond),
        ("weekday", weekday(&civil) + 1),
        ("day_of_year", day_of_year),
        ("offset_minutes", zone.offset(moment) / MINUTE_MS),
    ];

    lua.create_table(0, fields.len() as c_int);

    for (name, value) in fields {
        lua.push_integer(value);
        lua.set_field(-2, name);
    }

    Ok(1)
}

pub fn time_from_parts(lua: &mut Lua) -> Outcome {
    table_only(lua, 1, "from_parts")?;
    let zone = zone_in(lua, 2)?;

    let mut read = |name, fallback| {
        whole_field(lua, 1, name).map(|value: Option<i64>| value.unwrap_or(fallback))
    };

    let year = read("year", i64::MIN)?;

    let civil = Civil {
        year,
        month: read("month", 1)?,
        day: read("day", 1)?,
        hour: read("hour", 0)?,
        minute: read("minute", 0)?,
        second: read("second", 0)?,
        millisecond: read("millisecond", 0)?,
    };

    if year == i64::MIN {
        return Err("astral.time.from_parts: 'year' is missing".into());
    }

    give(lua, civil.exists().then(|| zone.moment(&civil)))
}

fn sum(lua: &mut Lua, units: &[(&str, i64)]) -> Result<i64, String> {
    let mut total = 0i64;

    for (name, size) in units {
        let count = whole_field(lua, 2, name)?.unwrap_or(0);
        total = count
            .checked_mul(*size)
            .and_then(|part| total.checked_add(part))
            .ok_or_else(|| format!("astral.time.add: '{name}' is too large"))?;
    }

    Ok(total)
}

pub fn time_add(lua: &mut Lua) -> Outcome {
    let moment = lua.check_integer(1)?;
    table_only(lua, 2, "add")?;
    let zone = zone_in(lua, 3)?;

    let amount = Amount {
        months: sum(lua, &[("years", MONTHS), ("months", 1)])?,
        days: sum(lua, &[("weeks", DAYS_PER_WEEK), ("days", 1)])?,
        milliseconds: sum(
            lua,
            &[
                ("hours", HOUR_MS),
                ("minutes", MINUTE_MS),
                ("seconds", SECOND_MS),
                ("milliseconds", 1),
            ],
        )?,
    };

    give(lua, add(moment, amount, &zone))
}

pub fn time_start_of(lua: &mut Lua) -> Outcome {
    let unit = lua.check_text(1)?;
    let moment = moment_or_now(lua, 2)?;
    let zone = zone_in(lua, 3)?;
    let start = start_of(&unit, moment, &zone).ok_or_else(|| {
        format!(
            "astral.time.start_of: '{unit}' is not 'minute', 'hour', 'day', 'week', 'month' or 'year'"
        )
    })?;

    give(lua, Some(start))
}

pub fn time_days_between(lua: &mut Lua) -> Outcome {
    let (from, to) = (lua.check_integer(1)?, lua.check_integer(2)?);
    let zone = zone_in(lua, 3)?;
    lua.push_integer(days_between(from, to, &zone));

    Ok(1)
}

/// What the clock in a named time zone shows, or nothing when the phone does not know the name.
pub fn time_zone(lua: &mut Lua) -> Outcome {
    let name = lua.check_text(1)?;
    let moment = moment_or_now(lua, 2)?;

    let Some(zone) = named_zone::find(&name) else {
        lua.push_nil();
        return Ok(1);
    };

    let reading = named_zone::read(&zone, moment);
    lua.create_table(0, 4);
    lua.push_str(&reading.name);
    lua.set_field(-2, "name");
    lua.push_str(&reading.abbreviation);
    lua.set_field(-2, "abbreviation");
    lua.push_integer(reading.offset_ms / MINUTE_MS);
    lua.set_field(-2, "offset_minutes");
    lua.push_bool(reading.is_dst);
    lua.set_field(-2, "dst");

    Ok(1)
}

pub fn time_zones(lua: &mut Lua) -> Outcome {
    let names = named_zone::names();
    lua.create_table(names.len() as c_int, 0);

    for (position, name) in (1..).zip(&names) {
        lua.push_str(name);
        lua.raw_set_index(-2, position);
    }

    Ok(1)
}

pub fn forget_test_zone() {
    TEST_ZONE.take();
}

/// Sets the time zone that an addon's test runs in, as pairs of a moment and the minutes that the
/// clock is ahead of UTC from then on.
pub fn set_test_zone(lua: &mut Lua) -> Outcome {
    let mut changes = Vec::new();

    for position in 1..=lua.len(1) {
        lua.raw_get_index(1, position);
        lua.raw_get_index(-1, 1);
        lua.raw_get_index(-2, 2);
        changes.push((lua.to_integer(-2), lua.to_integer(-1) * MINUTE_MS));
        lua.pop(3);
    }

    TEST_ZONE.set(changes);

    Ok(0)
}
