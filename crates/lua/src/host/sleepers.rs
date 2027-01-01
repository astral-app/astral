use std::collections::HashSet;
use std::sync::{PoisonError, RwLock};

use super::EVENT_ACTIVATION;

/// The events that start a sleeping addon, or nothing until someone counts them. It may name too many, never too few.
static WANTED: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// Forgets the events, because an addon was added or may sleep again.
pub fn forget() {
    *WANTED.write().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Counts the events anew. The caller holds the host lock.
pub fn note() {
    let wanted = super::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.enabled && !plugin.running() && !plugin.failed)
        .flat_map(|plugin| plugin.package.activation_values(EVENT_ACTIVATION))
        .map(str::to_owned)
        .collect();

    *WANTED.write().unwrap_or_else(PoisonError::into_inner) = Some(wanted);
}

/// Whether a sleeping addon may want an event, without the host lock.
pub fn may_want(event: &str) -> bool {
    WANTED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_none_or(|wanted| wanted.contains(event))
}
