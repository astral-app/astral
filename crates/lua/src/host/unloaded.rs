use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::discord::cache as discord;
use crate::wire::refresh_scope::Scope;

const MOST_WAITING: usize = 256;
const PAUSES_MS: [u64; 6] = [250, 500, 500, 1000, 2000, 4000];

/// Messages whose record Discord has not stored yet, each with its channel.
#[derive(Default)]
struct Waiting {
    messages: BTreeMap<u64, (String, usize)>,
    checking: bool,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting {
    messages: BTreeMap::new(),
    checking: false,
});

fn locked() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_stored(channel: &str, message: u64) -> bool {
    discord::raw_message(channel, &message.to_string()).is_some()
}

fn check_after(pause_ms: u64) {
    crate::support::executor::after(Duration::from_millis(pause_ms), check);
}

/// Draws the messages again that are stored by now. One that stays away is given up after the last pause.
fn check() {
    let waiting = std::mem::take(&mut locked().messages);
    let mut stored = Scope::default();
    let mut missing = BTreeMap::new();

    for (message, (channel, tries)) in waiting {
        if is_stored(&channel, message) {
            stored.messages.insert(message);
        } else if tries + 1 < PAUSES_MS.len() {
            missing.insert(message, (channel, tries + 1));
        }
    }

    let next = {
        let mut waiting = locked();

        for (message, entry) in missing {
            waiting.messages.entry(message).or_insert(entry);
        }

        let fewest = waiting.messages.values().map(|(_, tries)| *tries).min();
        waiting.checking = fewest.is_some();

        fewest
    };

    if let Some(tries) = next {
        check_after(PAUSES_MS[tries]);
    }

    if !stored.messages.is_empty() {
        super::redraw_parts(stored);
    }
}

/// Draws a message again once Discord has stored it. Does nothing when it is stored already.
pub fn refresh_when_loaded(channel: &str, message: u64) {
    if is_stored(channel, message) {
        return;
    }

    let mut waiting = locked();

    if waiting.messages.len() >= MOST_WAITING && !waiting.messages.contains_key(&message) {
        return;
    }

    waiting
        .messages
        .entry(message)
        .or_insert_with(|| (channel.to_owned(), 0));

    if !std::mem::replace(&mut waiting.checking, true) {
        drop(waiting);
        check_after(PAUSES_MS[0]);
    }
}
