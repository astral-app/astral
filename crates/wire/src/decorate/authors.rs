use super::{AtomicBool, Callback, Mutex, Ordering, TRACK_CAPACITY, lock};

static AUTHORS_LEARNED: AtomicBool = AtomicBool::new(false);
static UNAUTHORED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
static AUTHORS: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

const SPREAD: u64 = 0x9E37_79B9_7F4A_7C15;
const SLOT_SHIFT: u32 = u64::BITS - TRACK_CAPACITY.ilog2();

/// Ids that differ only in when they were made share their low bits, so the slot comes from all of them.
pub(super) fn author_slot(message: u64) -> usize {
    (message.wrapping_mul(SPREAD) >> SLOT_SHIFT) as usize
}

pub(super) const MAX_UNAUTHORED: usize = 256;

pub type AuthorPrefetch = unsafe fn(users: *const u64, count: usize);

pub(super) static AUTHOR_PREFETCH: Callback = Callback::new();

pub fn astral_wire_set_author_prefetch(prefetch: Option<AuthorPrefetch>) {
    AUTHOR_PREFETCH.set(prefetch);
}

pub(super) fn prefetch_authors(users: &mut Vec<u64>) {
    users.sort_unstable();
    users.dedup();

    if users.is_empty() {
        return;
    }

    if let Some(prefetch) = AUTHOR_PREFETCH.get::<AuthorPrefetch>() {
        unsafe { prefetch(users.as_ptr(), users.len()) };
    }
}

pub(super) fn remember_author(message: u64, user: u64) -> bool {
    let mut authors = lock(&AUTHORS);

    if authors.is_empty() {
        authors.resize(TRACK_CAPACITY, (0, 0));
    }

    let slot = &mut authors[author_slot(message)];

    if *slot == (message, user) {
        return false;
    }

    *slot = (message, user);
    drop(authors);

    if forget_unauthored(message) {
        AUTHORS_LEARNED.store(true, Ordering::Release);
    }

    true
}

pub(super) fn note_unauthored(message: u64) {
    let mut unauthored = lock(&UNAUTHORED);

    if unauthored.contains(&message) {
        return;
    }

    if unauthored.len() >= MAX_UNAUTHORED {
        unauthored.remove(0);
    }

    unauthored.push(message);
}

pub(super) fn forget_unauthored(message: u64) -> bool {
    let mut unauthored = lock(&UNAUTHORED);

    let Some(position) = unauthored.iter().position(|entry| *entry == message) else {
        return false;
    };

    unauthored.swap_remove(position);
    true
}

pub fn authors_learned() -> bool {
    AUTHORS_LEARNED.load(Ordering::Acquire)
}

pub fn mark_authors_learned() {
    AUTHORS_LEARNED.store(true, Ordering::Release);
}

pub fn take_authors_learned() -> bool {
    AUTHORS_LEARNED.swap(false, Ordering::AcqRel)
}

pub fn author_of(message: u64) -> u64 {
    if message == 0 {
        return 0;
    }

    let authors = lock(&AUTHORS);
    authors
        .get(author_slot(message))
        .filter(|entry| entry.0 == message)
        .map_or(0, |entry| entry.1)
}

pub fn wire_message_author(message: u64) -> u64 {
    author_of(message)
}
