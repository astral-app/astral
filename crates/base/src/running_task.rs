use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

const SLOTS: usize = 32;

struct Slot {
    thread: AtomicUsize,
    name: AtomicPtr<u8>,
    length: AtomicUsize,
}

static RUNNING: [Slot; SLOTS] = [const {
    Slot {
        thread: AtomicUsize::new(0),
        name: AtomicPtr::new(core::ptr::null_mut()),
        length: AtomicUsize::new(0),
    }
}; SLOTS];

#[cfg(unix)]
fn current_thread() -> usize {
    unsafe { libc::pthread_self() as usize }
}

#[cfg(not(unix))]
fn current_thread() -> usize {
    0
}

fn own_slot(thread: usize) -> Option<&'static Slot> {
    RUNNING
        .iter()
        .find(|slot| slot.thread.load(Ordering::Acquire) == thread)
}

fn claim(name: &'static str) -> Option<&'static Slot> {
    let thread = current_thread();

    if thread == 0 || own_slot(thread).is_some() {
        return None;
    }

    let slot = RUNNING.iter().find(|slot| {
        slot.thread
            .compare_exchange(0, thread, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
    })?;
    slot.length.store(name.len(), Ordering::Relaxed);
    slot.name.store(name.as_ptr().cast_mut(), Ordering::Release);

    Some(slot)
}

fn release(slot: &Slot) {
    slot.name.store(core::ptr::null_mut(), Ordering::Relaxed);
    slot.thread.store(0, Ordering::Release);
}

/// Runs a job while this thread is known to run it, so a crash can name it.
pub fn run(name: &'static str, job: impl FnOnce()) {
    let slot = claim(name);
    job();

    if let Some(slot) = slot {
        release(slot);
    }
}

/// The job this thread runs. A signal handler may call it: it neither allocates nor locks.
pub fn name() -> Option<&'static str> {
    let thread = current_thread();

    if thread == 0 {
        return None;
    }

    let slot = own_slot(thread)?;
    let name = slot.name.load(Ordering::Acquire);

    (!name.is_null()).then(|| unsafe {
        core::str::from_utf8_unchecked(core::slice::from_raw_parts(
            name,
            slot.length.load(Ordering::Relaxed),
        ))
    })
}
