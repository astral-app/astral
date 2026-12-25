use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

type Work = Box<dyn FnOnce() + Send>;

static VISIBLE: AtomicBool = AtomicBool::new(false);
static WAITING: Mutex<Vec<Work>> = Mutex::new(Vec::new());

pub fn visible() -> bool {
    VISIBLE.load(Ordering::Acquire)
}

pub fn set(visible: bool) {
    VISIBLE.store(visible, Ordering::Release);
    crate::wire::loops::set_hidden(!visible);

    if visible {
        crate::wire::loops::note_touch();
        super::host::wake_tweens();
        run_waiting();
    }
}

fn run_waiting() {
    let waiting = core::mem::take(&mut *WAITING.lock().unwrap_or_else(PoisonError::into_inner));

    for work in waiting {
        crate::support::executor::spawn(work);
    }
}

/// Runs `work` now when Discord is on screen, and otherwise once it comes back.
pub fn when_visible(work: impl FnOnce() + Send + 'static) {
    WAITING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Box::new(work));

    if visible() {
        run_waiting();
    }
}
