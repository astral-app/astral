use astral_core::app::daylight::{Daylight, daylight, zone_coordinates};

use astral_core::app::theme_schedule::{
    DAY_STARTS, NIGHT_STARTS, Period, minutes_to_change, period_at, period_for,
    period_with_daylight,
};

#[test]
fn the_day_runs_from_seven_to_seven() {
    assert_eq!(period_at(0), Period::Night);
    assert_eq!(period_at(DAY_STARTS - 1), Period::Night);
    assert_eq!(period_at(DAY_STARTS), Period::Day);
    assert_eq!(period_at(12 * 60), Period::Day);
    assert_eq!(period_at(NIGHT_STARTS - 1), Period::Day);
    assert_eq!(period_at(NIGHT_STARTS), Period::Night);
    assert_eq!(period_at(23 * 60 + 59), Period::Night);
}

#[test]
fn following_the_system_uses_its_appearance_when_known() {
    let noon = 12 * 60;

    assert_eq!(period_for(noon, true, Some(true)), Period::Night);
    assert_eq!(period_for(0, true, Some(false)), Period::Day);
    assert_eq!(period_for(noon, true, None), Period::Day);
    assert_eq!(period_for(noon, false, Some(true)), Period::Day);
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

    assert_eq!(
        period_with_daylight(7 * 60 + 59, false, None, Some(sun)),
        Period::Night
    );
    assert_eq!(
        period_with_daylight(8 * 60, false, None, Some(sun)),
        Period::Day
    );
    assert_eq!(
        period_with_daylight(17 * 60, false, None, Some(sun)),
        Period::Night
    );
    assert_eq!(
        period_with_daylight(12 * 60, true, Some(true), Some(sun)),
        Period::Night
    );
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
        minutes_to_change(NIGHT_STARTS, false, None, None),
        Some(12 * 60)
    );
    assert_eq!(
        minutes_to_change(evening, false, None, Some(sun)),
        Some(13 * 60 + 5)
    );
    assert_eq!(minutes_to_change(evening, true, None, None), Some(5));
    assert_eq!(minutes_to_change(evening, true, Some(true), None), None);
}
