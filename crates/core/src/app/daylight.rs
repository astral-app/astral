use std::f64::consts::PI;

use super::zone_coordinates::ZONES;

const MINUTES_PER_DAY: i64 = 24 * 60;
const SUN_ZENITH_DEGREES: f64 = 90.833;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Daylight {
    pub sunrise: u32,
    pub sunset: u32,
}

impl Daylight {
    pub fn is_day(self, minute_of_day: u32) -> bool {
        if self.sunrise <= self.sunset {
            (self.sunrise..self.sunset).contains(&minute_of_day)
        } else {
            minute_of_day >= self.sunrise || minute_of_day < self.sunset
        }
    }
}

pub fn zone_coordinates(zone: &str) -> Option<(f64, f64)> {
    ZONES
        .binary_search_by(|(name, _, _)| (*name).cmp(zone))
        .ok()
        .map(|index| (f64::from(ZONES[index].1), f64::from(ZONES[index].2)))
}

pub fn daylight(
    day_of_year: u32,
    latitude: f64,
    longitude: f64,
    utc_offset_minutes: i64,
) -> Option<Daylight> {
    let gamma = 2.0 * PI / 365.0 * f64::from(day_of_year);
    let equation_of_time = 229.18
        * (0.000_075 + 0.001_868 * gamma.cos()
            - 0.032_077 * gamma.sin()
            - 0.014_615 * (2.0 * gamma).cos()
            - 0.040_849 * (2.0 * gamma).sin());
    let declination = 0.006_918 - 0.399_912 * gamma.cos() + 0.070_257 * gamma.sin()
        - 0.006_758 * (2.0 * gamma).cos()
        + 0.000_907 * (2.0 * gamma).sin()
        - 0.002_697 * (3.0 * gamma).cos()
        + 0.001_48 * (3.0 * gamma).sin();
    let latitude = latitude.to_radians();
    let cosine = SUN_ZENITH_DEGREES.to_radians().cos() / (latitude.cos() * declination.cos())
        - latitude.tan() * declination.tan();

    if !(-1.0..=1.0).contains(&cosine) {
        return None;
    }

    let hour_angle = cosine.acos().to_degrees();

    let local = |angle: f64| {
        let utc = 720.0 - 4.0 * (longitude + angle) - equation_of_time;
        u32::try_from((utc.round() as i64 + utc_offset_minutes).rem_euclid(MINUTES_PER_DAY)).ok()
    };

    Some(Daylight {
        sunrise: local(hour_angle)?,
        sunset: local(-hour_angle)?,
    })
}

pub fn local_zone() -> Option<String> {
    if let Some(zone) = crate::support::local_clock::chosen_name() {
        return Some(zone);
    }

    if let Ok(zone) = std::env::var("TZ") {
        let zone = zone.trim_start_matches(':');

        if zone_coordinates(zone).is_some() {
            return Some(zone.to_owned());
        }
    }

    platform_zone().filter(|zone| zone_coordinates(zone).is_some())
}

#[cfg(target_os = "android")]
fn platform_zone() -> Option<String> {
    let mut value = [0 as libc::c_char; 92];

    let length = unsafe {
        libc::__system_property_get(c"persist.sys.timezone".as_ptr(), value.as_mut_ptr())
    };

    (length > 0).then(|| {
        unsafe { core::ffi::CStr::from_ptr(value.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    })
}

#[cfg(not(target_os = "android"))]
fn platform_zone() -> Option<String> {
    let target = std::fs::read_link("/etc/localtime").ok()?;
    let target = target.to_string_lossy();
    let (_, zone) = target.split_once("zoneinfo/")?;

    Some(zone.to_owned())
}
