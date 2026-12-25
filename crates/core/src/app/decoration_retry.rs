use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const SOON: Duration = Duration::from_millis(100);
const LATER: Duration = Duration::from_secs(1);

static SCHEDULED: AtomicBool = AtomicBool::new(false);

fn delay() -> Option<Duration> {
    if super::decorations_pending() {
        return Some(SOON);
    }

    (crate::wire::patch::refresh_busy()
        || crate::wire::mentions::astral_wire_pending_mentions() != 0)
        .then_some(LATER)
}

/// When to look for waiting decorations again, or `None` while nothing waits or a look is planned already.
pub fn plan() -> Option<Duration> {
    let delay = delay()?;

    (!SCHEDULED.swap(true, Ordering::SeqCst)).then_some(delay)
}

/// Has to run when the planned look begins, or when it could not be planned.
pub fn begin() {
    SCHEDULED.store(false, Ordering::SeqCst);
}
