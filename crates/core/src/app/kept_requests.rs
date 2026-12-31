//! Keeps what addons ask of other servers on the phone, so a check can press everything without anything being sent.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

pub struct Asked {
    pub request: u64,
    pub options: Value,
}

static KEPT: Mutex<Option<Vec<Asked>>> = Mutex::new(None);

fn kept() -> MutexGuard<'static, Option<Vec<Asked>>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keeps every request from now on, or lets them go out again.
pub fn keep(on: bool) {
    *kept() = on.then(Vec::new);
}

/// The requests since the last call. Each one waits for `answer`.
pub fn take() -> Vec<Asked> {
    kept().as_mut().map(std::mem::take).unwrap_or_default()
}

pub fn answer(request: u64, answer: &Value) {
    crate::lua::host::complete_network_request(request, answer);
}

pub(super) fn takes(request: u64, options: &Value) -> bool {
    let mut kept = kept();

    let Some(asked) = kept.as_mut() else {
        return false;
    };

    asked.push(Asked {
        request,
        options: options.clone(),
    });

    true
}
