use astral_core::app::usage_hours::Uncounted;

const DAY_SECONDS: u64 = 24 * 60 * 60;

#[test]
fn short_visits_add_up_across_restarts() {
    let file = std::env::temp_dir().join(format!("astral-hours-{}.toml", std::process::id()));
    let mut uncounted = Uncounted::read(&file);
    uncounted.add("1", 40);
    assert_eq!(uncounted.take_minutes("1"), 0);
    assert!(uncounted.write(&file));

    let mut restarted = Uncounted::read(&file);
    restarted.add("1", 45);
    assert_eq!(restarted.take_minutes("1"), 1);
    assert_eq!(restarted.seconds("1"), 25);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn every_account_keeps_its_time_and_at_most_a_day() {
    let mut uncounted = Uncounted::default();
    uncounted.add("1", 600);
    uncounted.add("2", 60);
    assert_eq!(uncounted.take_minutes("2"), 1);
    assert_eq!(uncounted.take_minutes("1"), 10);
    uncounted.add("2", DAY_SECONDS * 2);
    assert_eq!(uncounted.seconds("2"), DAY_SECONDS);
}

#[test]
fn only_a_few_accounts_wait() {
    let mut uncounted = Uncounted::default();

    for account in 1..=9 {
        uncounted.add(&account.to_string(), account * 60);
    }

    assert_eq!(uncounted.seconds("1"), 0);
    assert_eq!(uncounted.seconds("9"), 540);
}

#[test]
fn hours_that_cannot_be_read_are_moved_aside() {
    let root = std::env::temp_dir().join(format!("astral-damaged-hours-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let file = root.join("uncounted-hours.toml");
    std::fs::write(&file, "person = 90\nother = ").unwrap();

    let hours = Uncounted::read(&file);
    assert_eq!(hours.seconds("person"), 0);
    assert!(hours.write(&file));

    let kept = std::fs::read_to_string(root.join("uncounted-hours.toml.damaged")).unwrap();
    assert!(kept.starts_with("person = 90"));
    std::fs::remove_dir_all(root).unwrap();
}
