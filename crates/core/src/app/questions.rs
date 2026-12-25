use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

const LAST: u64 = i64::MAX as u64;

type Answer = Box<dyn FnOnce(bool) + Send>;

static ASKED: AtomicU64 = AtomicU64::new(0);
static OPEN: Mutex<BTreeMap<u64, Answer>> = Mutex::new(BTreeMap::new());

fn open() -> MutexGuard<'static, BTreeMap<u64, Answer>> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Shows a question under a number of its own, so only its own answer reaches `answer`.
pub fn ask(spec: &Value, answer: impl FnOnce(bool) + Send + 'static) {
    let request = LAST - ASKED.fetch_add(1, Ordering::Relaxed);
    open().insert(request, Box::new(answer));

    if !super::confirm(request, &spec.to_string()) {
        open().remove(&request);
    }
}

/// Shows a question that only a yes does something for.
pub fn ask_to(spec: &Value, accepted: impl FnOnce() + Send + 'static) {
    ask(spec, move |yes| {
        if yes {
            accepted();
        }
    });
}

pub fn any_open() -> bool {
    newest().is_some()
}

/// The number of the question that was asked last and still waits for an answer.
pub fn newest() -> Option<u64> {
    open().keys().next().copied()
}

/// Hands an answer to the question it belongs to, and says whether there was one.
pub fn answered(request: u64, accepted: bool) -> bool {
    let question = open().remove(&request);

    question.is_some_and(|answer| {
        answer(accepted);
        true
    })
}
