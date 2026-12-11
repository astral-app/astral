use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

pub type Listener = Arc<dyn Fn() + Send + Sync>;

const STEP_PERCENT: u8 = 5;

struct Progress {
    done: usize,
    total: usize,
    reported: u8,
    listener: Listener,
}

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

        if now < entry.reported.saturating_add(STEP_PERCENT) {
            return;
        }

        entry.reported = now;
        entry.listener.clone()
    };

    listener();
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
