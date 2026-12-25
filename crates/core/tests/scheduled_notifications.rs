use astral_core::app::scheduled_notifications::{Schedule, Scheduled};

const LIMIT: i32 = 64;

fn scheduled(id: i32, at_ms: i64) -> Scheduled {
    Scheduled {
        id,
        at_ms,
        title: format!("Reminder {id}"),
        payload: r#"{"body":"Take a \"break\""}"#.to_owned(),
    }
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

    for id in 0..=LIMIT {
        schedule.add(scheduled(id + 10, i64::from(id)));
    }

    assert_eq!(schedule.all().len(), LIMIT as usize);
    assert_eq!(schedule.take(2), None);
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn an_overdue_notification_is_due_now() {
    assert_eq!(scheduled(1, 5_000).delay_ms(3_000), 2_000);
    assert_eq!(scheduled(1, 5_000).delay_ms(8_000), 0);
}
