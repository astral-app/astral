use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use astral_base::bytes::find;

use super::decorate::wire_message_author;
use super::format::{MAX_SPANS, Span, scan};
use super::ids::astral_wire_current_channel;
use super::patch::SOURCE_PREFIX;
use super::tag::Op;

const SHORTEST_ID: usize = 15;
const LONGEST_ID: usize = 20;
const MOST_IDS: usize = 256;
const MOST_ASKED: usize = 4096;
const USER_NAMES: [&[u8]; 3] = [b"member", b"user", b"avatars/"];

/// The messages, users, channels and named elements whose parts of the screen are drawn again.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    pub messages: BTreeSet<u64>,
    pub users: BTreeSet<u64>,
    pub channels: BTreeSet<u64>,
    pub elements: BTreeSet<Vec<u8>>,
}

/// What is known about one part of the screen. Zero stands for unknown.
#[derive(Clone, Copy, Default)]
pub struct Part<'a> {
    pub identifier: &'a [u8],
    pub message: u64,
    pub user: u64,
}

/// One part an unlimited refresh asked again, and whether it came out different.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub identifier: Vec<u8>,
    pub message: u64,
    pub user: u64,
    pub changed: bool,
}

impl Asked {
    pub fn part(&self) -> Part<'_> {
        Part {
            identifier: &self.identifier,
            message: self.message,
            user: self.user,
        }
    }
}

enum Pending {
    Nothing,
    Some(Scope),
    Everything,
}

static PENDING: Mutex<Pending> = Mutex::new(Pending::Nothing);
static RECORDING: AtomicBool = AtomicBool::new(false);
static ASKED: Mutex<Vec<Asked>> = Mutex::new(Vec::new());
static PARTS: AtomicUsize = AtomicUsize::new(0);
static CURRENT: Mutex<Option<Arc<Scope>>> = Mutex::new(None);

fn locked<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ids(text: &[u8]) -> impl Iterator<Item = u64> + '_ {
    text.split(|byte| !byte.is_ascii_digit())
        .filter(|digits| (SHORTEST_ID..=LONGEST_ID).contains(&digits.len()))
        .filter_map(|digits| std::str::from_utf8(digits).ok()?.parse().ok())
}

fn names_a_user(identifier: &[u8]) -> bool {
    USER_NAMES
        .iter()
        .any(|name| find(identifier, name).is_some())
}

impl Scope {
    fn len(&self) -> usize {
        self.messages.len() + self.users.len() + self.channels.len() + self.elements.len()
    }

    fn join(&mut self, other: Self) {
        self.messages.extend(other.messages);
        self.users.extend(other.users);
        self.channels.extend(other.channels);
        self.elements.extend(other.elements);
    }

    fn touches_message(&self, part: Part) -> bool {
        if part.message == 0 {
            return ids(part.identifier).next().is_none();
        }

        self.messages.contains(&part.message)
    }

    fn touches_user(&self, part: Part) -> bool {
        if ids(part.identifier).any(|id| self.users.contains(&id)) {
            return true;
        }

        let user = match part.user {
            0 if part.message != 0 => wire_message_author(part.message),
            user => user,
        };

        if user != 0 {
            return self.users.contains(&user);
        }

        part.message != 0 || !names_a_user(part.identifier) || ids(part.identifier).next().is_none()
    }

    fn touches_channel(&self, part: Part) -> bool {
        if part.message != 0 {
            return self.channels.contains(&astral_wire_current_channel());
        }

        let mut named = ids(part.identifier).peekable();

        named.peek().is_none() || named.any(|id| self.channels.contains(&id))
    }

    fn touches_element(&self, part: Part) -> bool {
        let source = part.identifier.strip_prefix(SOURCE_PREFIX);

        self.elements.iter().any(|element| {
            part.identifier.starts_with(element)
                || source.is_some_and(|source| source.starts_with(element))
        })
    }

    /// Whether a part belongs to what is drawn again. A part that cannot be told apart does.
    pub fn touches(&self, part: Part) -> bool {
        (!self.messages.is_empty() && self.touches_message(part))
            || (!self.users.is_empty() && self.touches_user(part))
            || (!self.channels.is_empty() && self.touches_channel(part))
            || self.touches_element(part)
    }
}

/// Adds to what the next refresh draws again. A full refresh that already waits stays full.
pub fn narrow(scope: Scope) {
    let mut pending = locked(&PENDING);

    match &mut *pending {
        Pending::Everything => {}
        Pending::Some(waiting) => {
            waiting.join(scope);

            if waiting.len() > MOST_IDS {
                *pending = Pending::Everything;
            }
        }
        Pending::Nothing => *pending = Pending::Some(scope),
    }
}

/// Makes the next refresh a full one.
pub fn widen() {
    *locked(&PENDING) = Pending::Everything;
}

/// Limits the refresh functions to the waiting scope until it is dropped.
pub struct Refreshing;

impl Refreshing {
    pub fn begin(everything: bool) -> Self {
        let pending = std::mem::replace(&mut *locked(&PENDING), Pending::Nothing);

        *locked(&CURRENT) = match pending {
            Pending::Some(scope) if !everything => Some(Arc::new(scope)),
            _ => None,
        };

        Self
    }
}

impl Drop for Refreshing {
    fn drop(&mut self) {
        *locked(&CURRENT) = None;
    }
}

/// What the running refresh is limited to, or `None` while it draws everything.
pub fn current() -> Option<Arc<Scope>> {
    locked(&CURRENT).clone()
}

/// Whether the running refresh covers a part.
pub fn covers(scope: Option<&Scope>, part: Part) -> bool {
    scope.is_none_or(|scope| scope.touches(part))
}

/// Keeps what each unlimited refresh asks again, for the studio.
pub fn record(on: bool) {
    RECORDING.store(on, Ordering::Relaxed);
    locked(&ASKED).clear();
}

/// Tells that the running refresh asked a part again.
pub fn asked(scope: Option<&Scope>, part: Part, changed: bool) {
    PARTS.fetch_add(1, Ordering::Relaxed);

    if scope.is_some() || !RECORDING.load(Ordering::Relaxed) {
        return;
    }

    let mut asked = locked(&ASKED);

    if asked.len() < MOST_ASKED {
        asked.push(Asked {
            identifier: part.identifier.to_vec(),
            message: part.message,
            user: part.user,
            changed,
        });
    }
}

/// How many parts refreshes asked again since the last call.
pub fn take_parts() -> usize {
    PARTS.swap(0, Ordering::Relaxed)
}

/// The nodes a batch creates, changes or gives other children, counted from an offset in it.
pub fn changed_nodes(batch: &[u8], from: usize) -> Vec<i32> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let found = scan(batch, &mut spans).unwrap_or_default();
    let nodes: BTreeSet<i32> = spans[..found]
        .iter()
        .filter(|span| span.start >= from && span.id != 0)
        .filter(|span| span.op == Op::Create || span.op == Op::Update || span.op == Op::SetChildren)
        .map(|span| span.id)
        .collect();

    nodes.into_iter().collect()
}

/// What unlimited refreshes asked since the last call.
pub fn take_asked() -> Vec<Asked> {
    std::mem::take(&mut *locked(&ASKED))
}
