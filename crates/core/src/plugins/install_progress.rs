use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub type Listener = Arc<dyn Fn() + Send + Sync>;

const STEP_PERCENT: u8 = 5;
/// Drawing the page again takes longer than writing a small file, so a quick install draws it only at its end.
const STEP_TIME: Duration = Duration::from_millis(150);

struct Progress {
    done: usize,
    total: usize,
    reported: u8,
    reported_at: Instant,
    stopping: bool,
    committed: bool,
    listener: Listener,
}

thread_local! {
    static RUNNING: RefCell<String> = const { RefCell::new(String::new()) };
}

pub const STOPPED: &str = "stopped";

static PROGRESS: Mutex<Option<HashMap<String, Progress>>> = Mutex::new(None);

fn progress() -> MutexGuard<'static, Option<HashMap<String, Progress>>> {
    PROGRESS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn percent(done: usize, total: usize) -> u8 {
    if total == 0 {
        return 0;
    }

    u8::try_from(done.min(total) * 100 / total).unwrap_or(100)
}

pub fn begin(identifier: &str, listener: Listener) {
    progress().get_or_insert_with(HashMap::new).insert(
        identifier.to_owned(),
        Progress {
            done: 0,
            total: 0,
            reported: 0,
            reported_at: Instant::now(),
            stopping: false,
            committed: false,
            listener,
        },
    );
}

pub fn expect(identifier: &str, files: usize) {
    if let Some(entry) = progress().as_mut().and_then(|all| all.get_mut(identifier)) {
        entry.total += files;
    }
}

pub fn advance(identifier: &str) {
    let listener = {
        let mut guard = progress();
        let Some(entry) = guard.as_mut().and_then(|all| all.get_mut(identifier)) else {
            return;
        };
        entry.done += 1;
        let now = percent(entry.done, entry.total);

        if now < entry.reported.saturating_add(STEP_PERCENT)
            || entry.reported_at.elapsed() < STEP_TIME
        {
            return;
        }

        entry.reported = now;
        entry.reported_at = Instant::now();
        entry.listener.clone()
    };

    listener();
}

fn with_entry<T>(identifier: &str, work: impl FnOnce(&mut Progress) -> T) -> Option<T> {
    progress().as_mut()?.get_mut(identifier).map(work)
}

/// Names the install this thread works on, so that what it installs on the way stops with it.
pub fn run_as(identifier: &str) {
    RUNNING.with_borrow_mut(|running| identifier.clone_into(running));
}

pub fn running() -> String {
    RUNNING.with_borrow(Clone::clone)
}

/// Asks an install to stop. It no longer can once its files are being put in place.
pub fn stop(identifier: &str) -> bool {
    with_entry(identifier, |entry| {
        entry.stopping = !entry.committed;
        entry.stopping
    })
    .unwrap_or(false)
}

/// Lets an install that was asked to stop go on.
pub fn resume(identifier: &str) -> bool {
    with_entry(identifier, |entry| std::mem::take(&mut entry.stopping)).unwrap_or(false)
}

pub fn is_stopping(identifier: &str) -> bool {
    with_entry(identifier, |entry| entry.stopping).unwrap_or(false)
}

pub fn restart(identifier: &str) {
    with_entry(identifier, |entry| {
        entry.done = 0;
        entry.total = 0;
        entry.reported = 0;
    });
}

pub fn check(running: &str) -> Result<(), String> {
    if is_stopping(running) {
        Err(STOPPED.to_owned())
    } else {
        Ok(())
    }
}

/// The last moment at which the running install can still be stopped.
pub fn commit(identifier: &str) -> Result<(), String> {
    let running = running();

    with_entry(&running, |entry| {
        if entry.stopping {
            return Err(STOPPED.to_owned());
        }

        entry.committed = running == identifier;
        Ok(())
    })
    .unwrap_or(Ok(()))
}

pub fn finish(identifier: &str) {
    if let Some(all) = progress().as_mut() {
        all.remove(identifier);
    }
}

pub fn percent_of(identifier: &str) -> Option<u8> {
    progress()
        .as_ref()?
        .get(identifier)
        .filter(|entry| entry.total > 0)
        .map(|entry| percent(entry.done, entry.total))
}
