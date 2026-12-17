use std::time::Duration;

use astral_lua::host::freeze::{Verdict, held, message, thread_cpu_time, verdict};

#[test]
fn a_quick_callback_is_fine() {
    assert_eq!(verdict(0, Duration::from_millis(900)), Verdict::Fine);
    assert_eq!(verdict(1, Duration::from_millis(900)), Verdict::Fine);
}

#[test]
fn the_second_slow_callback_pauses_the_plugin() {
    assert_eq!(verdict(0, Duration::from_millis(1200)), Verdict::Slow);
    assert_eq!(verdict(1, Duration::from_millis(1200)), Verdict::Pause);
}

#[test]
fn one_frozen_callback_pauses_the_plugin() {
    assert_eq!(verdict(0, Duration::from_secs(5)), Verdict::Pause);
}

#[test]
fn the_pause_names_the_stage_and_time() {
    assert_eq!(
        message("events.on", Duration::from_millis(5250)),
        "paused after events.on held Discord for 5.2 s; turn it back on in its settings once it is fixed"
    );
}

#[test]
fn time_suspended_in_the_background_is_not_held() {
    let suspended = held(
        Duration::from_secs(1215),
        Some(Duration::from_millis(40)),
        Some(Duration::from_millis(52)),
    );

    assert_eq!(suspended, Duration::from_millis(12));
    assert_eq!(verdict(0, suspended), Verdict::Fine);
}

#[test]
fn wall_time_counts_without_a_thread_clock() {
    assert_eq!(
        held(Duration::from_secs(6), None, None),
        Duration::from_secs(6)
    );
}

#[test]
fn a_busy_callback_still_counts() {
    let before = thread_cpu_time().expect("thread clock");
    let started = std::time::Instant::now();
    let working = || {
        thread_cpu_time()
            .expect("thread clock")
            .saturating_sub(before)
    };
    let mut spin = 0_u64;

    while working() < Duration::from_millis(200) {
        spin = std::hint::black_box(spin.wrapping_add(1));
    }

    let used = held(started.elapsed(), Some(before), thread_cpu_time());
    assert!(used >= Duration::from_millis(150), "{used:?}");
}
