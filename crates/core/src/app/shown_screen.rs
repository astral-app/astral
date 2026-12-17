use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use crate::wire::replay::{self, Replay};

pub const SETTING: &str = "keep-screen";
const MAXIMUM_WAITING_BYTES: usize = 8 << 20;

struct Kept {
    replay: Replay,
    waiting: Vec<Vec<u8>>,
    waiting_bytes: usize,
}

impl Kept {
    fn catch_up(&mut self) {
        self.replay
            .learn_names(crate::wire::properties::all_names());

        for batch in std::mem::take(&mut self.waiting) {
            if let Some(batch) = replay::read(&batch) {
                self.replay.apply_batch(&batch);
            }
        }

        self.waiting_bytes = 0;
    }
}

static KEEPING: AtomicBool = AtomicBool::new(false);
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

pub fn keep() {
    *KEPT.lock().unwrap_or_else(PoisonError::into_inner) = Some(Kept {
        replay: Replay::default(),
        waiting: Vec::new(),
        waiting_bytes: 0,
    });
    KEEPING.store(true, Ordering::Release);
}

pub fn note(batch: &[u8]) {
    if batch.is_empty() || !KEEPING.load(Ordering::Acquire) {
        return;
    }

    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(kept) = kept.as_mut() else {
        return;
    };
    kept.waiting.push(batch.to_vec());
    kept.waiting_bytes += batch.len();

    if kept.waiting_bytes > MAXIMUM_WAITING_BYTES {
        kept.catch_up();
    }
}

pub fn tree() -> Option<Value> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = kept.as_mut()?;
    kept.catch_up();

    kept.replay.tree()
}
