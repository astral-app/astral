use astral_core::app::theme_schedule::{DAY_STARTS, NIGHT_STARTS, Period, period_at, period_for};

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
