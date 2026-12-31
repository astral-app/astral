use std::collections::BTreeSet;

use astral_base::local_clock::LocalZone;

use crate::clock::Clock;
use crate::snapshot::{Message, Person, Polling, Snapshot};
use crate::text::Writing;

const ATTACHMENT: &str = "Tap to see attachment";

/// What a notification says about a message: its words without formatting, or that there is more to see.
pub fn notification_text(message: &Message, snapshot: &Snapshot, me: &Person) -> String {
    let writing = Writing {
        snapshot,
        me: Some(me),
        clock: Clock {
            now_ms: 0,
            zone: &LocalZone::default(),
        },
        starter: None,
        private: false,
        revealed: &BTreeSet::new(),
        playing: None,
        polling: &Polling::default(),
        read_to: None,
    };

    let words = writing.plain(&message.content);

    if words.trim().is_empty() {
        ATTACHMENT.to_owned()
    } else {
        words
    }
}
