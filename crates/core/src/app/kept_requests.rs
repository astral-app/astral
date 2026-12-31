//! Keeps what addons ask of other servers on the phone, so a check can press everything without anything being sent.

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

pub struct Asked {
    pub request: u64,
    pub options: Value,
}

#[derive(Default)]
struct Keeping {
    everything: bool,
    addresses: BTreeSet<String>,
    asked: Vec<Asked>,
}

static KEPT: Mutex<Keeping> = Mutex::new(Keeping {
    everything: false,
    addresses: BTreeSet::new(),
    asked: Vec::new(),
});

fn kept() -> MutexGuard<'static, Keeping> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A URL without its query and fragment.
pub fn address_of(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or(url)
}

/// Keeps every request from now on, or lets them go out again.
pub fn keep(on: bool) {
    *kept() = Keeping {
        everything: on,
        ..Keeping::default()
    };
}

/// Keeps the requests to one address from now on.
pub fn keep_for(address: &str) {
    kept().addresses.insert(address_of(address).to_owned());
}

/// The requests since the last call. Each one waits for `answer`.
pub fn take() -> Vec<Asked> {
    std::mem::take(&mut kept().asked)
}

pub fn answer(request: u64, answer: &Value) {
    crate::lua::host::complete_network_request(request, answer);
}

pub(super) fn takes(request: u64, options: &Value) -> bool {
    let mut kept = kept();
    let address = address_of(options["url"].as_str().unwrap_or_default());

    if !kept.everything && !kept.addresses.contains(address) {
        return false;
    }

    kept.asked.push(Asked {
        request,
        options: options.clone(),
    });

    true
}
