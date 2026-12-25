use astral_core::app::notices::{Answer, Notice};
use astral_core::app::scheduled_notifications::{LIMIT, Schedule, Scheduled, Turn, named_id};

fn scheduled(id: i32, at_ms: i64) -> Scheduled {
    Scheduled {
        id,
        at_ms,
        armed: false,
        notice: Notice {
            id: format!("a/{id}"),
            title: format!("Reminder {id}"),
            body: "Take a \"break\"".to_owned(),
            reply: Some(Answer {
                title: "Reply".to_owned(),
                ..Answer::default()
            }),
            ..Notice::default()
        },
    }
}

#[test]
fn a_reminder_an_older_astral_saved_is_still_shown() {
    let state = std::env::temp_dir().join(format!("astral-older-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(
        state.join("scheduled-notifications.toml"),
        "[[notifications]]\nid = 4\nat_ms = 9000\ntitle = \"Tea\"\npayload = '{\"id\":\"a/tea\",\"body\":\"Ready\",\"reply\":null}'\n",
    )
    .unwrap();
    let [saved] = Schedule::in_directory(&state).all().try_into().unwrap();

    assert_eq!(saved.name(), "a/tea");
    assert_eq!(saved.notice.title, "Tea");
    assert_eq!(saved.notice.body, "Ready");
    std::fs::remove_dir_all(&state).unwrap();
}

#[test]
fn a_scheduled_notification_survives_a_restart_and_shows_once() {
    let state = std::env::temp_dir().join(format!("astral-scheduled-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();
    let schedule = Schedule::in_directory(&state);
    assert!(schedule.add(scheduled(2, 9_000)));
    assert!(schedule.add(scheduled(1, 5_000)));

    let restarted = Schedule::in_directory(&state);
    assert_eq!(restarted.all(), [scheduled(1, 5_000), scheduled(2, 9_000)]);
    assert_eq!(restarted.take(1), Some(scheduled(1, 5_000)));
    assert_eq!(restarted.take(1), None);
    assert_eq!(schedule.all(), [scheduled(2, 9_000)]);

    for id in 1..LIMIT as i32 {
        assert!(schedule.add(scheduled(id + 10, i64::from(id))));
    }

    assert!(!schedule.add(scheduled(9_999, 1)));
    assert!(schedule.add(scheduled(2, 1)));
    assert_eq!(schedule.all().len(), LIMIT);
    assert_eq!(schedule.take(2), Some(scheduled(2, 1)));
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn an_overdue_notification_is_due_now() {
    assert_eq!(scheduled(1, 5_000).delay_ms(3_000), 2_000);
    assert_eq!(scheduled(1, 5_000).delay_ms(8_000), 0);
}

#[test]
fn a_system_that_holds_few_gets_the_next_ones_as_room_opens() {
    let state = std::env::temp_dir().join(format!("astral-turns-{}", std::process::id()));
    std::fs::create_dir_all(&state).unwrap();
    let schedule = Schedule::in_directory(&state);

    for id in 1..=4 {
        schedule.add(scheduled(id, i64::from(id) * 1_000));
    }

    let ids =
        |notifications: &[Scheduled]| notifications.iter().map(|one| one.id).collect::<Vec<_>>();
    let first = schedule.turn(0, 2);
    assert_eq!(ids(&first.next), [1, 2]);
    assert_eq!(ids(&first.later), [3, 4]);

    let second = schedule.turn(3_500, 2);
    assert_eq!(ids(&second.overdue), [3]);
    assert_eq!(ids(&second.next), [4]);
    assert_eq!(schedule.turn(9_000, 2), Turn::default());
    assert!(schedule.all().is_empty());
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn a_named_notification_keeps_its_number() {
    assert_eq!(named_id("reminders/1"), named_id("reminders/1"));
    assert_ne!(named_id("reminders/1"), named_id("reminders/2"));
    assert!(named_id("reminders/1") >= 0);
}
