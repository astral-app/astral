use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::Value;

const LISTS: [&str; 9] = [
    "catalog",
    "plugins",
    "themes",
    "iconPacks",
    "emojiPacks",
    "fontPacks",
    "soundPacks",
    "shaders",
    "bundles",
];

pub type Versions = HashMap<String, String>;
pub type Pending = Vec<(Value, &'static str)>;

#[derive(Default)]
struct Read {
    lists: HashMap<&'static str, Value>,
    versions: HashMap<&'static str, Rc<Versions>>,
    pending: Option<Rc<Pending>>,
}

thread_local! {
    static READ: RefCell<Option<Read>> = const { RefCell::new(None) };
}

struct Ending;

impl Drop for Ending {
    fn drop(&mut self) {
        READ.take();
    }
}

fn with<T>(work: impl FnOnce(&mut Read) -> T) -> Option<T> {
    READ.with_borrow_mut(|read| read.as_mut().map(work))
}

pub fn once<T>(build: impl FnOnce() -> T) -> T {
    if READ.with_borrow(Option::is_some) {
        return build();
    }

    READ.set(Some(Read::default()));
    let _ending = Ending;

    build()
}

pub fn list(method: &str, read: impl FnOnce() -> Value) -> Value {
    let Some(name) = LISTS.iter().find(|name| **name == method) else {
        return read();
    };

    if let Some(known) = with(|known| known.lists.get(name).cloned()).flatten() {
        return known;
    }

    let found = read();
    with(|known| known.lists.insert(name, found.clone()));

    found
}

pub fn versions(kind: &'static str, read: impl FnOnce() -> Versions) -> Rc<Versions> {
    if let Some(known) = with(|known| known.versions.get(kind).cloned()).flatten() {
        return known;
    }

    let found = Rc::new(read());
    with(|known| known.versions.insert(kind, found.clone()));

    found
}

pub fn pending(read: impl FnOnce() -> Pending) -> Rc<Pending> {
    if let Some(known) = with(|known| known.pending.clone()).flatten() {
        return known;
    }

    let found = Rc::new(read());
    with(|known| known.pending = Some(found.clone()));

    found
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use serde_json::json;

    use super::{list, once, pending};

    #[test]
    fn a_page_reads_each_list_once_and_the_next_page_reads_it_again() {
        let reads = Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            json!([reads.get()])
        };

        for page in 1..=2 {
            once(|| {
                assert_eq!(list("plugins", read), json!([page]));
                assert_eq!(once(|| list("plugins", read)), json!([page]));
            });
        }

        assert_eq!(list("plugins", read), json!([3]));
        assert_eq!(list("plugins", read), json!([4]));
        once(|| assert_ne!(list("catalogState", read), list("catalogState", read)));
    }

    #[test]
    fn updates_are_looked_for_once_a_page() {
        let looks = Cell::new(0);
        let look = || {
            looks.set(looks.get() + 1);
            Vec::new()
        };

        once(|| (pending(look), pending(look)));
        assert_eq!(looks.get(), 1);
    }
}
