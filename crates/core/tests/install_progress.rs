use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use astral_core::plugins::install_progress::{
    advance, begin, commit, expect, finish, is_stopping, percent, percent_of, resume, run_as, stop,
};

#[test]
fn percent_rounds_down_and_caps() {
    assert_eq!(percent(0, 0), 0);
    assert_eq!(percent(1, 3), 33);
    assert_eq!(percent(3, 3), 100);
    assert_eq!(percent(5, 3), 100);
}

#[test]
fn listeners_hear_steps_only_now_and_then() {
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
    assert_eq!(heard.load(Ordering::Relaxed), 0);

    std::thread::sleep(std::time::Duration::from_millis(160));
    advance("progress.test");
    advance("progress.test");
    assert_eq!(heard.load(Ordering::Relaxed), 1);
    finish("progress.test");
    assert_eq!(percent_of("progress.test"), None);
}

#[test]
fn an_install_stops_until_its_files_are_put_in_place() {
    begin("stop.test", Arc::new(|| {}));
    run_as("stop.test");

    assert!(stop("stop.test"));
    assert!(commit("stop.dependency").is_err());
    assert!(resume("stop.test"));
    assert!(commit("stop.dependency").is_ok());
    assert!(stop("stop.test"));
    assert!(resume("stop.test"));
    assert!(commit("stop.test").is_ok());
    assert!(!stop("stop.test"));
    assert!(!is_stopping("stop.test"));

    run_as("");
    finish("stop.test");
    assert!(!stop("stop.test"));
}

#[test]
fn unknown_installs_report_nothing() {
    advance("progress.unknown");
    assert_eq!(percent_of("progress.unknown"), None);
}
