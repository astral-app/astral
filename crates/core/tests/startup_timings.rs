use std::time::Duration;

use astral_core::settings::pages::startup_timings::{bar, timeline};
use astral_core::support::trace::{Phase, outermost};

fn phase(name: &str, thread: u64, start: u64, duration: u64) -> Phase {
    Phase {
        name: name.into(),
        thread,
        start: Duration::from_millis(start),
        duration: Duration::from_millis(duration),
    }
}

#[test]
fn keeps_only_the_outermost_span_on_each_thread() {
    let phases = [
        phase("start", 1, 10, 200),
        phase("configure pages", 1, 50, 40),
        phase("load plugins", 2, 60, 120),
        phase("tiny", 1, 300, 0),
        phase("blip", 3, 5, 0),
    ];
    let names: Vec<String> = outermost(&phases, Duration::from_millis(1))
        .into_iter()
        .map(|phase| phase.name)
        .collect();

    assert_eq!(names, ["blip", "start", "load plugins", "tiny"]);
}

#[test]
fn shows_each_milestone_once() {
    let phases = [
        phase("first frame", 1, 400, 0),
        phase("prepare", 1, 0, 80),
        phase("first frame", 1, 9_000, 0),
    ];
    let names: Vec<String> = timeline(&phases)
        .into_iter()
        .map(|phase| phase.name)
        .collect();

    assert_eq!(names, ["prepare", "first frame"]);
}

#[test]
fn draws_a_bar_where_the_phase_sits_in_the_launch() {
    let total = Duration::from_millis(1_000);

    assert_eq!(
        bar(&phase("start", 1, 0, 500), total)
            .chars()
            .filter(|glyph| *glyph == '\u{2588}')
            .count(),
        10
    );
    assert!(bar(&phase("late", 1, 900, 100), total).ends_with('\u{2588}'));
    assert_eq!(bar(&phase("instant", 1, 0, 0), total).chars().count(), 20);
}

#[test]
fn the_general_row_opens_the_timings() {
    let destination = astral_core::settings::pages::action(
        "general",
        "startup-timings",
        std::sync::Arc::new(|| {}),
    );

    assert_eq!(destination.as_deref(), Some("startup-timings"));
}
