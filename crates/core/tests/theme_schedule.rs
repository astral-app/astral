use astral_core::app::daylight::{Daylight, daylight, zone_coordinates};

use astral_core::app::theme_schedule::{USUAL_DAY, day_exception, is_day};
use astral_core::lua::host::exceptions::minutes_to_edge;

const NOON: u32 = 12 * 60;

fn day_at(
    minute: u32,
    follow_system: bool,
    system_dark: Option<bool>,
    daylight: Option<Daylight>,
) -> bool {
    let day = day_exception(follow_system, system_dark, daylight);

    is_day(&day, system_dark, minute)
}

fn minutes_to_change(
    minute: u32,
    follow_system: bool,
    system_dark: Option<bool>,
    daylight: Option<Daylight>,
) -> Option<u32> {
    let hours = day_exception(follow_system, system_dark, daylight).hours?;

    minutes_to_edge(&[hours], minute)
}

#[test]
fn the_day_runs_from_seven_to_seven() {
    for (minute, day) in [
        (0, false),
        (7 * 60 - 1, false),
        (7 * 60, true),
        (NOON, true),
        (19 * 60 - 1, true),
        (19 * 60, false),
        (24 * 60 - 1, false),
    ] {
        assert_eq!(day_at(minute, false, None, None), day, "{minute}");
    }
}

#[test]
fn following_the_system_uses_its_appearance_when_known() {
    assert!(!day_at(NOON, true, Some(true), None));
    assert!(day_at(0, true, Some(false), None));
    assert!(day_at(NOON, true, None, None));
    assert!(day_at(NOON, false, Some(true), None));
}

#[test]
fn berlin_sees_a_short_winter_day_and_a_long_summer_one() {
    let (latitude, longitude) = zone_coordinates("Europe/Berlin").unwrap();
    let winter = daylight(353, latitude, longitude, 60).unwrap();
    let summer = daylight(172, latitude, longitude, 120).unwrap();

    assert!(
        (8 * 60..8 * 60 + 30).contains(&winter.sunrise),
        "{winter:?}"
    );
    assert!(
        (15 * 60 + 45..16 * 60 + 15).contains(&winter.sunset),
        "{winter:?}"
    );
    assert!(
        (4 * 60 + 30..5 * 60).contains(&summer.sunrise),
        "{summer:?}"
    );
    assert!(
        (21 * 60 + 15..21 * 60 + 45).contains(&summer.sunset),
        "{summer:?}"
    );
}

#[test]
fn following_the_sun_switches_at_sunrise_and_sunset() {
    let sun = Daylight {
        sunrise: 8 * 60,
        sunset: 16 * 60,
    };

    assert!(!day_at(8 * 60 - 1, false, None, Some(sun)));
    assert!(day_at(8 * 60, false, None, Some(sun)));
    assert!(!day_at(17 * 60, false, None, Some(sun)));
    assert!(!day_at(NOON, true, Some(true), Some(sun)));
}

#[test]
fn a_day_that_ends_after_midnight_lasts_past_it() {
    let sun = Daylight {
        sunrise: 3 * 60,
        sunset: 30,
    };

    assert!(day_at(23 * 60, false, None, Some(sun)));
    assert!(day_at(29, false, None, Some(sun)));
    assert!(!day_at(30, false, None, Some(sun)));
}

#[test]
fn polar_nights_and_unknown_zones_have_no_daylight() {
    let (latitude, longitude) = zone_coordinates("Arctic/Longyearbyen").unwrap();

    assert_eq!(daylight(355, latitude, longitude, 60), None);
    assert_eq!(zone_coordinates("Mars/Olympus"), None);
}

#[test]
fn the_next_change_is_known_unless_the_system_decides() {
    let evening = 18 * 60 + 55;

    let sun = Daylight {
        sunrise: 8 * 60,
        sunset: 16 * 60,
    };

    assert_eq!(minutes_to_change(evening, false, None, None), Some(5));
    assert_eq!(
        minutes_to_change(USUAL_DAY.to, false, None, None),
        Some(12 * 60)
    );
    assert_eq!(
        minutes_to_change(evening, false, None, Some(sun)),
        Some(13 * 60 + 5)
    );
    assert_eq!(minutes_to_change(evening, true, None, None), Some(5));
    assert_eq!(minutes_to_change(evening, true, Some(true), None), None);
}
