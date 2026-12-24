use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::vm::Coroutine;

pub(crate) const MAIN_THREAD: usize = 0;

/// So few coroutines are kept even when they are all gone.
const FEWEST_TO_PRUNE: usize = 64;

/// The coroutines of a VM by their numbers, which rise and are never used again.
pub(crate) struct Threads {
    known: Vec<(usize, Weak<RefCell<Coroutine>>)>,
    next: usize,
    prune_at: usize,
}

impl Threads {
    pub(crate) fn new(main: &Rc<RefCell<Coroutine>>) -> Threads {
        Threads {
            known: vec![(MAIN_THREAD, Rc::downgrade(main))],
            next: MAIN_THREAD + 1,
            prune_at: FEWEST_TO_PRUNE,
        }
    }

    /// Keeps the coroutine that `make` creates for the number it is given.
    pub(crate) fn add(
        &mut self,
        make: impl FnOnce(usize) -> Rc<RefCell<Coroutine>>,
    ) -> Rc<RefCell<Coroutine>> {
        if self.known.len() >= self.prune_at {
            self.prune();
        }

        let thread = make(self.next);
        self.known.push((self.next, Rc::downgrade(&thread)));
        self.next += 1;
        thread
    }

    pub(crate) fn get(&self, id: usize) -> Option<Rc<RefCell<Coroutine>>> {
        let position = self
            .known
            .binary_search_by_key(&id, |(known, _)| *known)
            .ok()?;
        self.known[position].1.upgrade()
    }

    /// Forgets the coroutines that are gone, and the memory their counts still take.
    pub(crate) fn prune(&mut self) {
        self.known.retain(|(_, thread)| thread.strong_count() > 0);
        self.prune_at = FEWEST_TO_PRUNE.max(self.known.len() * 2);
        self.known.shrink_to(self.prune_at);
    }

    /// Every living coroutine besides the main one.
    pub(crate) fn coroutines(&self) -> impl Iterator<Item = (usize, Rc<RefCell<Coroutine>>)> {
        self.known
            .iter()
            .filter(|(id, _)| *id != MAIN_THREAD)
            .filter_map(|(id, thread)| Some((*id, thread.upgrade()?)))
    }

    pub(crate) fn count(&self) -> usize {
        self.known.len() - 1
    }
}
