use std::sync::atomic::{AtomicUsize, Ordering};

use astral_core::app::background::once;
use shuttle::sync::Arc;

const ITERATIONS: usize = 2000;
const CALLERS: usize = 3;

fn racing_finishers() {
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = calls.clone();
    let finish = once(Box::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));

    let callers: Vec<_> = (0..CALLERS)
        .map(|_| {
            let finish = finish.clone();
            shuttle::thread::spawn(move || {
                shuttle::thread::yield_now();
                finish();
            })
        })
        .collect();

    for caller in callers {
        caller.join().unwrap();
    }

    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn background_refresh_finishes_exactly_once_when_catalog_and_deadline_race() {
    shuttle::check_random(racing_finishers, ITERATIONS);
    shuttle::check_pct(racing_finishers, ITERATIONS, 3);
}
