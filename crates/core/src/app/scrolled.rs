//! How far an addon's own lists are scrolled, told at most once for each call the addon can take.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::lua::host::nodes;
use crate::support::executor;

static WAITING: Mutex<BTreeMap<String, Value>> = Mutex::new(BTreeMap::new());

fn waiting() -> std::sync::MutexGuard<'static, BTreeMap<String, Value>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn deliver() {
    let places = core::mem::take(&mut *waiting());

    for (identifier, place) in places {
        nodes::scroll_inserted_node(&identifier, &place);
    }
}

/// Keeps the newest place of a list until its addon can take it. `done` stays true once the list came to rest.
pub fn moved(identifier: &str, payload: &Value, has_settled: bool) {
    let points = |name: &str| payload[name].as_f64().unwrap_or_default();
    let place = json!({
        "offset": points("offset"),
        "viewport": points("viewport"),
        "content": points("content"),
        "done": has_settled,
    });
    let was_idle = {
        let mut waiting = waiting();
        let was_idle = waiting.is_empty();
        waiting.insert(identifier.to_owned(), place);
        was_idle
    };

    if was_idle {
        executor::spawn_in_order("scrolled".to_owned(), deliver);
    }
}
