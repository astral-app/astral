use jiff::Timestamp;
use jiff::tz::{self, TimeZone};

const SECOND_MS: i64 = 1000;

/// What a clock in a place such as `Europe/London` shows at a moment.
pub struct Reading {
    pub name: String,
    pub abbreviation: String,
    pub offset_ms: i64,
    pub is_dst: bool,
}

fn at(milliseconds: i64) -> Timestamp {
    Timestamp::from_millisecond(milliseconds).unwrap_or(if milliseconds < 0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

/// A time zone by its name in the time zone database of the phone.
pub fn find(name: &str) -> Option<TimeZone> {
    tz::db().get(name).ok().filter(|zone| !zone.is_unknown())
}

pub fn offset_ms(zone: &TimeZone, milliseconds: i64) -> i64 {
    i64::from(zone.to_offset(at(milliseconds)).seconds()) * SECOND_MS
}

pub fn read(zone: &TimeZone, milliseconds: i64) -> Reading {
    let info = zone.to_offset_info(at(milliseconds));

    Reading {
        name: zone.iana_name().unwrap_or("UTC").to_owned(),
        abbreviation: info.abbreviation().to_owned(),
        offset_ms: i64::from(info.offset().seconds()) * SECOND_MS,
        is_dst: info.dst().is_dst(),
    }
}

/// The names of the places the phone knows, without old names such as `EST5EDT`.
pub fn names() -> Vec<String> {
    let mut names: Vec<String> = tz::db()
        .available()
        .map(|name| name.as_str().to_owned())
        .filter(|name| name == "UTC" || name.contains('/') && !name.starts_with("Etc/"))
        .collect();
    names.sort_unstable();
    names.dedup();

    names
}
