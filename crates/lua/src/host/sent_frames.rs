use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const MOST_REMEMBERED: usize = 2048;
const REMEMBERED_FOR: Duration = Duration::from_secs(10);
const MOST_ANSWERS: usize = 16;

/// The addons that answered each other's events, the one that sent the newest last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Senders(Arc<[Arc<str>]>);

struct Sent {
    frame: u64,
    at: Instant,
    senders: Senders,
}

static SENT: Mutex<VecDeque<Sent>> = Mutex::new(VecDeque::new());

fn sent() -> MutexGuard<'static, VecDeque<Sent>> {
    SENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn key(frame: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    frame.hash(&mut hasher);

    hasher.finish()
}

impl Senders {
    pub fn newest(&self) -> &str {
        self.0.last().map_or("", |sender| sender)
    }

    /// The addons in the order they first answered.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();

        for sender in self.0.iter() {
            if !names.contains(&&**sender) {
                names.push(sender);
            }
        }

        names
    }

    pub fn is_loop(&self) -> bool {
        self.0.len() > MOST_ANSWERS && self.names().len() > 1
    }
}

/// Who sends an event that `sender` dispatches while it answers one that came from `answered`.
pub fn after(answered: Option<&Senders>, sender: &str) -> Senders {
    let before = answered.map_or(&[][..], |answered| &answered.0);
    let newest = &before[before.len().saturating_sub(MOST_ANSWERS)..];

    Senders(newest.iter().cloned().chain([Arc::from(sender)]).collect())
}

/// Keeps who sent a frame until it comes back through Discord's own path.
pub fn remember(frame: &str, senders: &Senders) {
    let mut sent = sent();

    if sent.len() == MOST_REMEMBERED {
        sent.pop_front();
    }

    sent.push_back(Sent {
        frame: key(frame.as_bytes()),
        at: Instant::now(),
        senders: senders.clone(),
    });
}

/// Who sent this frame, or `None` when it is Discord's. Each frame that was sent counts once.
pub fn take(frame: &[u8]) -> Option<Senders> {
    let mut sent = sent();
    let is_old = |entry: &Sent| entry.at.elapsed() > REMEMBERED_FOR;

    while sent.front().is_some_and(is_old) {
        sent.pop_front();
    }

    if sent.is_empty() {
        return None;
    }

    let key = key(frame);
    let position = sent.iter().position(|entry| entry.frame == key)?;

    sent.remove(position).map(|entry| entry.senders)
}

#[cfg(test)]
mod tests {
    use super::{MOST_ANSWERS, after, remember, take};

    #[test]
    fn a_frame_has_a_sender_once() {
        let senders = after(None, "a");
        remember("a frame sent once", &senders);

        assert_eq!(take(b"another frame"), None);
        assert_eq!(take(b"a frame sent once"), Some(senders));
        assert_eq!(take(b"a frame sent once"), None);
    }

    #[test]
    fn two_addons_that_keep_answering_are_a_loop_and_one_is_not() {
        let answers = |names: [&str; 2]| {
            (0..=MOST_ANSWERS).fold(None, |before, turn| {
                Some(after(before.as_ref(), names[turn % names.len()]))
            })
        };

        let both = answers(["a", "b"]).expect("senders");
        let alone = answers(["a", "a"]).expect("senders");

        assert!(both.is_loop() && !alone.is_loop());
        assert_eq!(both.names(), ["a", "b"]);
        assert_eq!(both.newest(), "a");
        assert!(!after(Some(&after(None, "a")), "b").is_loop());
    }
}
