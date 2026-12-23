use std::cell::Cell;
use std::ops::BitOr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use std::rc::Rc;

use crate::value::{Kind, Native, Userdata, Value};

/// What a string was made from. Strings built from it carry the same marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks(u8);

impl Marks {
    pub const NONE: Marks = Marks(0);
    /// Text people wrote in messages.
    pub const MESSAGE: Marks = Marks(1);
    /// What only the signed-in account can see.
    pub const ACCOUNT: Marks = Marks(2);

    pub fn from_bits(bits: u8) -> Marks {
        Marks(bits & (Marks::MESSAGE.0 | Marks::ACCOUNT.0))
    }

    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Marks) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Marks {
    type Output = Marks;

    fn bitor(self, other: Marks) -> Marks {
        Marks(self.0 | other.0)
    }
}

/// Threads inside a native call that has touched marked text.
static MARKED_CALLS: AtomicUsize = AtomicUsize::new(0);

/// Whether this process ever marked a string; until then no call looks for marks.
static USED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static CURRENT: Cell<Marks> = const { Cell::new(Marks::NONE) };
}

/// The marks of the native call running on this thread, which its new strings get.
#[inline(always)]
pub fn current() -> Marks {
    if MARKED_CALLS.load(Ordering::Relaxed) == 0 {
        return Marks::NONE;
    }

    CURRENT.get()
}

fn set_current(marks: Marks) {
    let before = CURRENT.replace(marks);

    if before.is_empty() && !marks.is_empty() {
        MARKED_CALLS.fetch_add(1, Ordering::Relaxed);
    } else if !before.is_empty() && marks.is_empty() {
        MARKED_CALLS.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Marks everything the running native call makes from here on.
#[inline(always)]
pub fn add(marks: Marks) {
    if !marks.is_empty() {
        used();
        set_current(current() | marks);
    }
}

pub(crate) fn used() {
    USED.store(true, Ordering::Relaxed);
}

/// Puts the marks back that were current when it was made.
pub struct Scope {
    before: Marks,
}

impl Scope {
    #[inline(always)]
    pub fn with(marks: Marks) -> Scope {
        let before = current();

        if before != marks {
            if !marks.is_empty() {
                used();
            }

            set_current(marks);
        }

        Scope { before }
    }
}

impl Drop for Scope {
    #[inline(always)]
    fn drop(&mut self) {
        if current() != self.before {
            set_current(self.before);
        }
    }
}

pub(crate) fn of_value(value: &Value) -> Marks {
    match value.kind() {
        Kind::Str(text) => crate::text::Str::marks(&text),
        Kind::Userdata(userdata) => userdata.marks.get(),
        _ => Marks::NONE,
    }
}

pub(crate) fn of_values(values: &[Value]) -> Marks {
    values
        .iter()
        .fold(Marks::NONE, |marks, value| marks | of_value(value))
}

/// Enters a native call: what it is given decides the marks of what it makes.
#[inline(always)]
pub(crate) fn enter(native: &Native, arguments: &[Value]) -> Scope {
    if USED.load(Ordering::Relaxed) {
        return Scope::with(native.marks | of_values(arguments));
    }

    Scope::with(Marks::NONE)
}

/// The object a method is called on, which remembers the marks of what it is given.
#[inline(always)]
pub(crate) fn receiver(arguments: &[Value]) -> Option<Rc<Userdata>> {
    if !USED.load(Ordering::Relaxed) {
        return None;
    }

    match arguments.first()?.kind() {
        Kind::Userdata(userdata) => Some((*userdata).clone()),
        _ => None,
    }
}

#[inline(always)]
pub(crate) fn keep(receiver: Option<&Userdata>) {
    if let Some(receiver) = receiver {
        receiver.marks.set(receiver.marks.get() | current());
    }
}
