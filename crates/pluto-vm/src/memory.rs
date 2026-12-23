use std::sync::atomic::{AtomicIsize, Ordering};

use crate::vm::{Error, Vm};

/// Smaller blocks are left out of the running count, which a collection corrects.
pub(crate) const COUNTED_BYTES: usize = 64;

const APPROXIMATE_OBJECT_BYTES: usize = 64;

static HELD: AtomicIsize = AtomicIsize::new(0);

#[inline(always)]
pub(crate) fn grew(bytes: usize) {
    if bytes >= COUNTED_BYTES {
        HELD.fetch_add(bytes as isize, Ordering::Relaxed);
    }
}

#[inline(always)]
pub(crate) fn shrank(bytes: usize) {
    if bytes >= COUNTED_BYTES {
        HELD.fetch_sub(bytes as isize, Ordering::Relaxed);
    }
}

pub(crate) fn resized(before: usize, after: usize) {
    shrank(before);
    grew(after);
}

#[inline(always)]
fn held() -> isize {
    HELD.load(Ordering::Relaxed)
}

/// What one VM holds: the bytes known when `mark` was taken, plus what changed since.
pub(crate) struct Account {
    used: isize,
    mark: isize,
    limit: isize,
    ceiling: isize,
    counting: bool,
}

impl Default for Account {
    fn default() -> Account {
        Account {
            used: 0,
            mark: 0,
            limit: isize::MAX,
            ceiling: isize::MAX,
            counting: false,
        }
    }
}

impl Account {
    fn restart(&mut self, used: isize) {
        self.used = used.max(0);
        self.mark = held();
        self.ceiling = self
            .mark
            .saturating_add(self.limit)
            .saturating_sub(self.used);
    }

    #[inline(always)]
    pub(crate) fn is_over(&self) -> bool {
        held() > self.ceiling
    }

    fn cannot_hold(&self, bytes: usize) -> bool {
        let bytes = isize::try_from(bytes).unwrap_or(isize::MAX);
        held().saturating_add(bytes) > self.ceiling
    }

    fn total(&self) -> isize {
        if self.counting {
            self.used + held() - self.mark
        } else {
            self.used
        }
    }

    pub(crate) fn measured(&mut self, bytes: usize) {
        self.restart(isize::try_from(bytes).unwrap_or(isize::MAX));
    }

    fn adopt(&mut self, bytes: usize) {
        if !self.counting && bytes >= COUNTED_BYTES {
            self.used += bytes as isize;
        }
    }

    pub(crate) fn start(&mut self) {
        self.counting = true;
        self.restart(self.used);
    }

    pub(crate) fn stop(&mut self) {
        self.used = self.total().max(0);
        self.counting = false;
    }
}

impl Vm {
    /// Limits the bytes that strings, tables, functions and coroutines may hold together.
    pub fn set_memory_limit(&mut self, bytes: usize) {
        self.heap.account.limit = isize::try_from(bytes).unwrap_or(isize::MAX);
        self.heap.account.restart(self.heap.account.used);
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
        if self.heap.due {
            self.collect_under_pressure();
        }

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
            return Err(Error::message("not enough memory").unlocated());
        }

        Ok(())
    }
}
