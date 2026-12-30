use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use astral_base::thread_priority::{self, Boost, Lowered};

struct Holder {
    thread: Lowered,
    boost: Option<Boost>,
}

static HOLDER: Mutex<Option<Holder>> = Mutex::new(None);
static HAS_LOWERED_HOLDER: AtomicBool = AtomicBool::new(false);
static BOOSTS: AtomicU64 = AtomicU64::new(0);
static LOWERED_SKIPS: AtomicU64 = AtomicU64::new(0);

fn holder() -> std::sync::MutexGuard<'static, Option<Holder>> {
    HOLDER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Called with the addon lock just taken.
pub(super) fn taken() {
    let Some(thread) = Lowered::current() else {
        return;
    };

    *holder() = Some(Holder {
        thread,
        boost: None,
    });
    HAS_LOWERED_HOLDER.store(true, Ordering::Release);
}

/// Called before the addon lock is given back. The boost of this thread ends when what this returns is dropped, after
/// the lock is free, so that a thread at a lowered priority never pauses while it still holds the lock.
pub(super) fn giving_back() -> Option<BoostedUntil> {
    if !thread_priority::is_lowered() {
        return None;
    }

    HAS_LOWERED_HOLDER.store(false, Ordering::Release);

    holder()
        .take()?
        .boost
        .map(|boost| BoostedUntil(Some(boost)))
}

pub(super) struct BoostedUntil(Option<Boost>);

impl Drop for BoostedUntil {
    fn drop(&mut self) {
        if let Some(boost) = self.0.take() {
            boost.end();
        }
    }
}

/// Runs the thread that holds the addon lock at the screen's priority until it gives the lock back or this is dropped.
pub(super) struct WaitingBoost;

impl WaitingBoost {
    pub(super) fn begin() -> Option<Self> {
        if !HAS_LOWERED_HOLDER.load(Ordering::Acquire) {
            return None;
        }

        let mut holder = holder();
        let held = holder.as_mut().filter(|held| held.boost.is_none())?;
        held.boost = Some(Boost::begin(held.thread)?);
        BOOSTS.fetch_add(1, Ordering::Relaxed);

        Some(Self)
    }
}

impl Drop for WaitingBoost {
    fn drop(&mut self) {
        if let Some(boost) = holder().as_mut().and_then(|held| held.boost.take()) {
            boost.end();
        }
    }
}

pub(super) fn note_skip() {
    if HAS_LOWERED_HOLDER.load(Ordering::Acquire) {
        LOWERED_SKIPS.fetch_add(1, Ordering::Relaxed);
    }
}

pub(super) fn boosts() -> u64 {
    BOOSTS.load(Ordering::Relaxed)
}

pub(super) fn lowered_skips() -> u64 {
    LOWERED_SKIPS.load(Ordering::Relaxed)
}
