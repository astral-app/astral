use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

const LONGEST_WAIT: Duration = Duration::from_secs(3);

struct Picks {
    asked: u64,
    answered: u64,
    found: Option<Value>,
}

static PICKS: Mutex<Picks> = Mutex::new(Picks {
    asked: 0,
    answered: 0,
    found: None,
});
static ANSWERED: Condvar = Condvar::new();

fn picks() -> MutexGuard<'static, Picks> {
    PICKS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn asked() -> u64 {
    let mut picks = picks();
    picks.asked += 1;
    picks.asked
}

pub fn answered(found: Option<Value>) {
    let mut picks = picks();
    picks.answered += 1;
    picks.found = found;
    ANSWERED.notify_all();
}

pub fn wait(ticket: u64) -> Option<Value> {
    let picks = picks();
    let (picks, timeout) = ANSWERED
        .wait_timeout_while(picks, LONGEST_WAIT, |picks| picks.answered < ticket)
        .unwrap_or_else(PoisonError::into_inner);

    if timeout.timed_out() {
        return None;
    }

    picks.found.clone()
}

pub fn described(
    identifier: Option<String>,
    label: Option<String>,
    path: Vec<String>,
    frame: [f64; 4],
) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("identifier".to_owned(), Value::from(identifier));
    fields.insert("label".to_owned(), Value::from(label));
    fields.insert("path".to_owned(), Value::from(path));
    fields.insert("frame".to_owned(), Value::from(frame.to_vec()));

    Value::Object(fields)
}
