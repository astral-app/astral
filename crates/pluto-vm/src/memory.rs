use std::cell::Cell;

use crate::value::{Kind, Value};
use crate::vm::{Error, Vm};

/// Smaller blocks are left out of the running count, which a collection corrects.
pub(crate) const COUNTED_BYTES: usize = 64;

const APPROXIMATE_OBJECT_BYTES: usize = 64;
const MEMORY_MESSAGE: &str = "not enough memory";

pub(crate) fn is_memory_error(error: &Value) -> bool {
    matches!(error.kind(), Kind::Str(text) if text.as_ref() == MEMORY_MESSAGE.as_bytes())
}

thread_local! {
    /// The bytes held by the VM that is running on this thread.
    static HELD: Cell<isize> = const { Cell::new(0) };
}

#[inline(always)]
fn change(bytes: isize) {
    HELD.with(|held| held.set(held.get() + bytes));
}

#[inline(always)]
pub(crate) fn grew(bytes: usize) {
    if bytes >= COUNTED_BYTES {
        change(bytes as isize);
    }
}

#[inline(always)]
pub(crate) fn shrank(bytes: usize) {
    if bytes >= COUNTED_BYTES {
        change(-(bytes as isize));
    }
}

/// Leaves what `work` makes and keeps out of the running VM's count.
pub(crate) fn uncounted<T>(work: impl FnOnce() -> T) -> T {
    let before = HELD.get();
    let result = work();
    HELD.set(before);
    result
}

pub(crate) fn resized(before: usize, after: usize) {
    shrank(before);
    grew(after);
}

/// What one VM holds. While it runs, the count lives in the thread's `HELD`, and the count of the
/// VM that called into it waits in `interrupted`.
pub(crate) struct Account {
    used: isize,
    interrupted: isize,
    limit: isize,
    counting: bool,
}

impl Default for Account {
    fn default() -> Account {
        Account {
            used: 0,
            interrupted: 0,
            limit: isize::MAX,
            counting: false,
        }
    }
}

impl Account {
    #[inline(always)]
    fn total(&self) -> isize {
        if self.counting { HELD.get() } else { self.used }
    }

    #[inline(always)]
    pub(crate) fn is_over(&self) -> bool {
        self.total() > self.limit
    }

    #[inline(always)]
    fn cannot_hold(&self, bytes: usize) -> bool {
        let bytes = isize::try_from(bytes).unwrap_or(isize::MAX);
        self.total().saturating_add(bytes) > self.limit
    }

    pub(crate) fn measured(&mut self, bytes: usize) {
        let bytes = isize::try_from(bytes).unwrap_or(isize::MAX);

        if self.counting {
            HELD.set(bytes);
        } else {
            self.used = bytes;
        }
    }

    fn adopt(&mut self, bytes: usize) {
        if !self.counting && bytes >= COUNTED_BYTES {
            self.used += bytes as isize;
        }
    }

    pub(crate) fn start(&mut self) {
        self.counting = true;
        self.interrupted = HELD.replace(self.used);
    }

    pub(crate) fn stop(&mut self) {
        self.used = HELD.replace(self.interrupted).max(0);
        self.counting = false;
    }
}

impl Vm {
    /// Limits the bytes that strings, tables, functions and coroutines may hold together.
    pub fn set_memory_limit(&mut self, bytes: usize) {
        self.heap.account.limit = isize::try_from(bytes).unwrap_or(isize::MAX);
    }

    /// The bytes held now. Small blocks are only included after a collection.
    pub fn memory(&self) -> usize {
        let counted = usize::try_from(self.heap.account.total()).unwrap_or(0);
        counted + self.heap.new_objects() * APPROXIMATE_OBJECT_BYTES
    }

    #[inline(always)]
    pub(crate) fn check_memory(&mut self) -> Result<(), Error> {
        if self.heap.account.is_over() {
            return self.reserve(0);
        }

        Ok(())
    }

    /// Counts what a native function left behind, which may be nothing but small blocks.
    #[inline(always)]
    pub(crate) fn settle_memory(&mut self) -> Result<(), Error> {
        self.collect_when_due();

        self.check_memory()
    }

    /// Counts a value the host made while no program was running.
    pub fn adopt(&mut self, bytes: usize) {
        self.heap.account.adopt(bytes);
    }

    /// Makes sure `bytes` more would still fit, collecting garbage first when they don't.
    #[inline(always)]
    pub(crate) fn reserve(&mut self, bytes: usize) -> Result<(), Error> {
        if self.heap.account.cannot_hold(bytes) {
            return self.reclaim(bytes);
        }

        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn reclaim(&mut self, bytes: usize) -> Result<(), Error> {
        self.collect_under_pressure();

        if self.heap.account.cannot_hold(bytes) {
            return Err(Error::message(MEMORY_MESSAGE).unlocated());
        }

        Ok(())
    }
}
