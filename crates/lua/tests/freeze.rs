use std::time::Duration;

use astral_lua::host::freeze::{Verdict, message, verdict};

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
