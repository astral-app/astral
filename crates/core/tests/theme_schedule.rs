use astral_core::app::theme_schedule::{DAY_STARTS, NIGHT_STARTS, Period, period_at};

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
