use std::time::{Duration, Instant};

use astral_core::diagnostics::frame_blame::{
    record_run, scroll_frame_at, scrolling_at, settled_at, smoothness, start, stop, tick_at,
};

const FRAME: Duration = Duration::from_micros(16_667);

#[test]
fn blames_dropped_frames_on_the_hooks_that_overlapped_them() {
    start();
    let origin = Instant::now();
    let mut now = origin;

    for _ in 0..10 {
        tick_at(now);
        now += FRAME;
    }

    record_run(
        "astral.slow",
        "message",
        now,
        now + Duration::from_millis(40),
    );
    record_run(
        "astral.quick",
        "message",
        now - Duration::from_millis(30),
        now - Duration::from_millis(20),
    );
    tick_at(now);
    now += Duration::from_millis(50);
    tick_at(now);
    now += Duration::from_millis(40);
    tick_at(now);
    let report = stop();
    assert_eq!(report["dropped"], 2);
    assert_eq!(report["unattributed"], 1);
    let culprits = report["culprits"].as_array().expect("culprits");
    assert_eq!(culprits.len(), 1);
    assert_eq!(culprits[0]["plugin"], "astral.slow");
    assert_eq!(culprits[0]["stage"], "message");
    assert_eq!(culprits[0]["frames"], 1);
    assert_eq!(culprits[0]["ms"], 40.0);
    assert!((report["budgetMs"].as_f64().unwrap() - 16.667).abs() < 0.01);
}

#[test]
fn records_nothing_while_stopped() {
    let now = Instant::now();
    record_run(
        "astral.idle",
        "message",
        now,
        now + Duration::from_millis(80),
    );
    tick_at(now);
    assert!(stop().is_null());
}

#[test]
fn late_frames_count_only_while_a_list_moves() {
    let mut now = Instant::now();
    assert!(scrolling_at(now));
    assert!(!scrolling_at(now));

    for _ in 0..10 {
        assert!(scroll_frame_at(now, FRAME));
        now += FRAME;
    }

    record_run("astral.slow", "message", now, now + FRAME);
    record_run("astral.slow", "text", now + FRAME, now + FRAME * 2);
    now += FRAME * 2;
    assert!(scroll_frame_at(now, FRAME));
    settled_at(now);
    assert!(!scroll_frame_at(now + FRAME, FRAME));

    now += Duration::from_secs(30);
    record_run("astral.idle", "message", now, now + FRAME);
    assert!(scrolling_at(now));
    assert!(scroll_frame_at(now, FRAME));
    assert!(scroll_frame_at(now + FRAME, FRAME));

    let seen = smoothness();
    assert_eq!((seen.frames, seen.late), (11, 1));
    assert_eq!(seen.longest, FRAME * 3);
    assert_eq!(seen.scrolled, FRAME * 13);
    assert_eq!(seen.culprits, [("astral.slow".to_owned(), FRAME * 2, 1)]);
}
