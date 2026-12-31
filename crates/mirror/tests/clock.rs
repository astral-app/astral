use astral_base::local_clock::LocalZone;
use astral_mirror::Clock;

const JANUARY_NOON: i64 = 1_768_478_400_000;
const JULY_NOON: i64 = 1_784_116_800_000;

#[test]
fn a_message_shows_the_time_that_was_on_the_clock_when_it_was_sent() {
    let berlin = LocalZone {
        name: "Europe/Berlin".to_owned(),
        changes: vec![
            (0, 3600),
            (1_774_746_000_000, 7200),
            (1_792_890_000_000, 3600),
        ],
    };

    let clock = Clock {
        now_ms: JULY_NOON,
        zone: &berlin,
    };

    assert_eq!(clock.time(JANUARY_NOON), "13:00");
    assert_eq!(clock.time(JULY_NOON), "14:00");
}
