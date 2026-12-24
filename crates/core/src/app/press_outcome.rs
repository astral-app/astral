use std::cell::Cell;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const LONGEST_WAIT: Duration = Duration::from_secs(3);

struct Presses {
    queued: u64,
    finished: u64,
    matched: bool,
    point: Option<(f64, f64)>,
}

static PRESSES: Mutex<Presses> = Mutex::new(Presses {
    queued: 0,
    finished: 0,
    matched: true,
    point: None,
});

static FINISHED: Condvar = Condvar::new();

thread_local! {
    static LOCATING: Cell<bool> = const { Cell::new(false) };
}

fn presses() -> MutexGuard<'static, Presses> {
    PRESSES.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn queued() {
    presses().queued += 1;
}

pub fn finished(matched: bool, point: Option<(f64, f64)>) {
    let mut presses = presses();
    presses.finished += 1;
    presses.matched = matched;
    presses.point = point;
    FINISHED.notify_all();
}

pub fn performed(matched: bool) {
    queued();
    finished(matched, None);
}

pub fn locate<T>(request: impl FnOnce() -> T) -> T {
    LOCATING.set(true);
    let answer = request();
    LOCATING.set(false);

    answer
}

pub fn locating() -> bool {
    LOCATING.get()
}

pub fn point() -> Option<(f64, f64)> {
    presses().point
}

pub fn count() -> u64 {
    presses().finished
}

pub fn answer_since(count: u64) -> Option<bool> {
    let presses = presses();

    (presses.finished > count).then_some(presses.matched)
}

pub fn wait(count: u64) -> bool {
    let presses = presses();

    if presses.finished >= presses.queued {
        return presses.finished == count || presses.matched;
    }

    let wanted = presses.queued;
    let (presses, timeout) = FINISHED
        .wait_timeout_while(presses, LONGEST_WAIT, |presses| presses.finished < wanted)
        .unwrap_or_else(PoisonError::into_inner);

    !timeout.timed_out() && presses.matched
}
