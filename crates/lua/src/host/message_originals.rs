use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Map, Value};

const MOST_UNCHANGED: usize = 500;
const MOST_BYTES: usize = 6 << 20;
const VALUE_BYTES: usize = size_of::<Value>();

pub type Fields = Map<String, Value>;

/// A message as Discord has it, and the fields that layers drew over it.
#[derive(Default)]
pub struct Original {
    pub fields: Fields,
    pub drawn: Fields,
    pub layered_by: BTreeSet<String>,
}

struct Kept {
    original: Original,
    turn: u64,
    bytes: usize,
}

/// The originals of messages, given up in the order they were last seen: first the ones no
/// layer changed, then changed ones outside the open chat once they take too much memory.
pub struct Originals {
    messages: HashMap<String, Kept>,
    unchanged: BTreeMap<u64, String>,
    changed: BTreeMap<u64, String>,
    turn: u64,
    bytes: usize,
    most_bytes: usize,
}

fn bytes_of(value: &Value) -> usize {
    VALUE_BYTES
        + match value {
            Value::String(text) => text.len(),
            Value::Array(values) => values.iter().map(bytes_of).sum(),
            Value::Object(fields) => bytes_in(fields),
            _ => 0,
        }
}

fn bytes_in(fields: &Fields) -> usize {
    fields
        .iter()
        .map(|(field, value)| size_of::<String>() + field.len() + bytes_of(value))
        .sum()
}

impl Original {
    fn is_in(&self, channel: &str) -> bool {
        self.fields.get("channel_id").and_then(Value::as_str) == Some(channel)
    }
}

impl Default for Originals {
    fn default() -> Self {
        Originals::within(MOST_BYTES)
    }
}

impl Originals {
    pub fn within(most_bytes: usize) -> Self {
        Originals {
            messages: HashMap::new(),
            unchanged: BTreeMap::new(),
            changed: BTreeMap::new(),
            turn: 0,
            bytes: 0,
            most_bytes,
        }
    }

    pub fn get(&self, id: &str) -> Option<&Original> {
        self.messages.get(id).map(|kept| &kept.original)
    }

    /// Every message, the ones a layer changed first.
    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.changed.values().chain(self.unchanged.values())
    }

    fn remove(&mut self, id: &str) {
        if let Some(kept) = self.messages.remove(id) {
            self.bytes -= kept.bytes;
            self.unchanged.remove(&kept.turn);
            self.changed.remove(&kept.turn);
        }
    }

    fn oldest_changed(&self, open_channel: &str) -> Option<String> {
        self.changed
            .values()
            .find(|id| {
                self.get(id)
                    .is_some_and(|original| !original.is_in(open_channel))
            })
            .or_else(|| self.changed.values().next())
            .cloned()
    }

    fn next_to_give_up(&self, open_channel: &str) -> Option<String> {
        let is_full = self.bytes > self.most_bytes;

        if is_full || self.unchanged.len() > MOST_UNCHANGED {
            let unchanged = self.unchanged.values().next().cloned();
            return unchanged.or_else(|| self.oldest_changed(open_channel));
        }

        None
    }

    /// Keeps a message and tells whether a changed one had to be given up for it.
    pub fn keep(&mut self, id: &str, original: Original, open_channel: &str) -> bool {
        self.remove(id);
        self.turn += 1;
        let bytes = bytes_in(&original.fields) + bytes_in(&original.drawn);

        let order = if original.drawn.is_empty() {
            &mut self.unchanged
        } else {
            &mut self.changed
        };

        order.insert(self.turn, id.to_owned());
        self.bytes += bytes;
        self.messages.insert(
            id.to_owned(),
            Kept {
                original,
                turn: self.turn,
                bytes,
            },
        );
        let changed = self.changed.len();

        while let Some(id) = self.next_to_give_up(open_channel) {
            self.remove(&id);
        }

        self.changed.len() < changed
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Fields, MOST_UNCHANGED, Original, Originals};

    const OPEN: &str = "1";
    const ELSEWHERE: &str = "2";

    fn message(channel: &str, is_changed: bool) -> Original {
        let mut drawn = Fields::new();

        if is_changed {
            drawn.insert("content".to_owned(), json!("drawn"));
        }

        Original {
            fields: Fields::from_iter([("channel_id".to_owned(), json!(channel))]),
            drawn,
            ..Original::default()
        }
    }

    #[test]
    fn changed_messages_outlast_unchanged_ones() {
        let mut originals = Originals::default();
        originals.keep("changed", message(ELSEWHERE, true), OPEN);
        originals.keep("seen again", message(ELSEWHERE, false), OPEN);
        originals.keep("seen once", message(ELSEWHERE, false), OPEN);
        originals.keep("seen again", message(ELSEWHERE, false), OPEN);

        for index in 0..MOST_UNCHANGED - 1 {
            assert!(!originals.keep(&index.to_string(), message(ELSEWHERE, false), OPEN));
        }

        assert!(originals.get("changed").is_some());
        assert!(originals.get("seen again").is_some());
        assert!(originals.get("seen once").is_none());
    }

    #[test]
    fn the_open_chat_is_given_up_last() {
        let mut originals = Originals::default();
        originals.keep("open", message(OPEN, true), OPEN);
        let bytes = originals.bytes;
        let mut originals = Originals::within(bytes * 2);
        originals.keep("open", message(OPEN, true), OPEN);
        originals.keep("elsewhere", message(ELSEWHERE, true), OPEN);
        assert!(originals.keep("another", message(ELSEWHERE, true), OPEN));
        assert!(originals.get("open").is_some());
        assert!(originals.get("elsewhere").is_none());
        assert!(originals.bytes <= bytes * 2);
    }
}
