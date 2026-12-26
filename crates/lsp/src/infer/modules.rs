use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::library::Library;
use super::model::{Records, Type};
use super::walk;

const MOST_MODULES: usize = 64;
const MOST_KEPT: usize = 128;

/// Gives the source of a file that `require` names, such as `lib.users`.
pub type ReadModule<'a> = &'a dyn Fn(&str) -> Option<String>;

/// What a file gives to the files that load it.
#[derive(Clone, Debug, Default)]
pub struct Module {
    pub(super) value: Type,
    /// The types behind `export`, by their name.
    pub(super) types: BTreeMap<String, Type>,
    /// The records that its values and types name, such as `lib.users.User`.
    pub(super) records: Records,
}

impl Module {
    pub fn value(&self) -> &Type {
        &self.value
    }

    pub fn type_names(&self) -> impl Iterator<Item = &str> {
        self.types.keys().map(String::as_str)
    }
}

type Read = (String, Option<u64>);

struct Kept {
    /// The files that were being read around it, when one of them loads it again.
    under: Option<Vec<String>>,
    reads: Vec<Read>,
    module: Rc<Module>,
}

thread_local! {
    static KEPT: RefCell<HashMap<String, Vec<Kept>>> = RefCell::default();
}

/// The files that one file loads, each read once.
pub(super) struct Modules<'a> {
    read: ReadModule<'a>,
    open: RefCell<Vec<String>>,
    seen: RefCell<HashMap<String, Option<Rc<Module>>>>,
    reads: RefCell<Vec<Vec<Read>>>,
    left: Cell<usize>,
    /// The place in `open` of the outermost file that was loaded again.
    repeated: Cell<usize>,
}

fn fingerprint(source: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

impl<'a> Modules<'a> {
    pub(super) fn new(read: ReadModule<'a>) -> Self {
        Self {
            read,
            open: RefCell::default(),
            seen: RefCell::default(),
            reads: RefCell::new(vec![Vec::new()]),
            left: Cell::new(MOST_MODULES),
            repeated: Cell::new(usize::MAX),
        }
    }

    pub(super) fn source(&self, name: &str) -> Option<String> {
        (self.read)(name)
    }

    fn note(&self, reads: &[Read]) {
        if let Some(last) = self.reads.borrow_mut().last_mut() {
            last.extend_from_slice(reads);
        }
    }

    fn kept(&self, name: &str) -> Option<Rc<Module>> {
        KEPT.with_borrow(|kept| {
            let found = kept.get(name)?.iter().find(|kept| {
                kept.under
                    .as_ref()
                    .is_none_or(|under| *under == *self.open.borrow())
                    && kept.reads.iter().all(|(name, known)| {
                        (self.read)(name).as_deref().map(fingerprint) == *known
                    })
            })?;

            self.note(&found.reads);

            if found.under.is_some() {
                self.repeated.set(0);
            }

            Some(found.module.clone())
        })
    }

    fn keep(&self, name: &str, reads: Vec<Read>, module: &Rc<Module>) {
        let is_repeated = self.repeated.get() < self.open.borrow().len();
        let under = is_repeated.then(|| self.open.borrow().clone());

        if !is_repeated {
            self.repeated.set(usize::MAX);
        }

        KEPT.with_borrow_mut(|kept| {
            if kept.len() >= MOST_KEPT {
                kept.clear();
            }

            let known = kept.entry(name.to_owned()).or_default();
            known.retain(|kept| kept.under != under);
            known.push(Kept {
                under,
                reads,
                module: module.clone(),
            });
        });
    }

    /// What `require(name)` gives, or nothing for a file that is not there or that is loading.
    pub(super) fn load(&self, name: &str, library: &Library) -> Option<Rc<Module>> {
        let open_at = self.open.borrow().iter().position(|open| open == name);

        if let Some(place) = open_at {
            self.repeated.set(self.repeated.get().min(place));
            return None;
        }

        if let Some(found) = self.seen.borrow().get(name) {
            return found.clone();
        }

        self.left.set(self.left.get().checked_sub(1)?);
        let found = self.kept(name).or_else(|| self.inferred(name, library));

        if self.repeated.get() == usize::MAX {
            self.seen
                .borrow_mut()
                .insert(name.to_owned(), found.clone());
        }

        found
    }

    fn inferred(&self, name: &str, library: &Library) -> Option<Rc<Module>> {
        let source = (self.read)(name);
        let read = (name.to_owned(), source.as_deref().map(fingerprint));

        let Some(source) = source else {
            self.note(&[read]);
            return None;
        };

        self.open.borrow_mut().push(name.to_owned());
        self.reads.borrow_mut().push(vec![read]);
        let module = Rc::new(walk::module(&source, name, library, self));
        self.open.borrow_mut().pop();
        let reads = self.reads.borrow_mut().pop().unwrap_or_default();
        self.note(&reads);
        self.keep(name, reads, &module);

        Some(module)
    }
}
