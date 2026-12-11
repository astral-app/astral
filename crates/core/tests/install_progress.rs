use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use astral_core::plugins::install_progress::{advance, begin, expect, finish, percent, percent_of};

#[test]
fn percent_rounds_down_and_caps() {
    assert_eq!(percent(0, 0), 0);
    assert_eq!(percent(1, 3), 33);
    assert_eq!(percent(3, 3), 100);
    assert_eq!(percent(5, 3), 100);
}

#[test]
fn listeners_hear_each_five_percent_step_once() {
    let heard = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&heard);
    begin(
        "progress.test",
        Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }),
    );
    expect("progress.test", 100);

    for _ in 0..10 {
        advance("progress.test");
    }

    assert_eq!(percent_of("progress.test"), Some(10));
    assert_eq!(heard.load(Ordering::Relaxed), 2);
    finish("progress.test");
    assert_eq!(percent_of("progress.test"), None);
}

#[test]
fn unknown_installs_report_nothing() {
    advance("progress.unknown");
    assert_eq!(percent_of("progress.unknown"), None);
}
