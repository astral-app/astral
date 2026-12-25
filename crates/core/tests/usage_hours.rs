use astral_core::app::usage_hours::Uncounted;

const DAY_SECONDS: u64 = 24 * 60 * 60;

#[test]
fn short_visits_add_up_across_restarts() {
    let file = std::env::temp_dir().join(format!("astral-hours-{}.toml", std::process::id()));
    let mut uncounted = Uncounted::read(&file);
    uncounted.add("1", 40);
    assert_eq!(uncounted.take_minutes(), 0);
    assert!(uncounted.write(&file));

    let mut restarted = Uncounted::read(&file);
    restarted.add("1", 45);
    assert_eq!(restarted.take_minutes(), 1);
    assert_eq!(restarted.seconds, 25);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn time_belongs_to_one_account_and_stays_within_a_day() {
    let mut uncounted = Uncounted::default();
    uncounted.add("1", 600);
    uncounted.add("2", 60);
    assert_eq!(uncounted.take_minutes(), 1);
    uncounted.add("2", DAY_SECONDS * 2);
    assert_eq!(uncounted.seconds, DAY_SECONDS);
}
