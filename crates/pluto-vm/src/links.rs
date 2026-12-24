use std::cell::Cell;
use std::marker::PhantomData;
use std::ops::Deref;
use std::ptr;
use std::rc::Rc;

/// The place of an object in the list of its VM. The object leaves the list when it is dropped,
/// so its memory is free at once.
pub(crate) struct Link {
    previous: Cell<*const Link>,
    next: Cell<*const Link>,
}

impl Default for Link {
    fn default() -> Link {
        Link {
            previous: Cell::new(ptr::null()),
            next: Cell::new(ptr::null()),
        }
    }
}

impl Drop for Link {
    #[inline(always)]
    fn drop(&mut self) {
        let (previous, next) = (self.previous.get(), self.next.get());

        if !next.is_null() {
            unsafe {
                (*previous).next.set(next);
                (*next).previous.set(previous);
            }
        }
    }
}

/// # Safety
///
/// `LINK` is the offset of a `Link` in the type.
pub(crate) unsafe trait Linked {
    const LINK: usize;
}

/// A value with a place in the list of its VM, which it leaves before the value is dropped.
pub struct Tracked<T> {
    link: Link,
    value: T,
}

impl<T> Tracked<T> {
    #[inline(always)]
    pub(crate) fn new(value: T) -> Rc<Tracked<T>> {
        Rc::new(Tracked {
            link: Link::default(),
            value,
        })
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

unsafe impl<T> Linked for Tracked<T> {
    const LINK: usize = std::mem::offset_of!(Tracked<T>, link);
}

/// Every living object of one kind, newest last.
pub(crate) struct Links<T: Linked> {
    ends: *mut Link,
    kind: PhantomData<T>,
}

impl<T: Linked> Default for Links<T> {
    fn default() -> Links<T> {
        let ends = Box::into_raw(Box::new(Link::default()));

        unsafe {
            (*ends).previous.set(ends);
            (*ends).next.set(ends);
        }

        Links {
            ends,
            kind: PhantomData,
        }
    }
}

impl<T: Linked> Links<T> {
    #[inline(always)]
    pub(crate) fn push(&mut self, object: &Rc<T>) {
        let ends = self.ends.cast_const();

        unsafe {
            let link = Rc::as_ptr(object).byte_add(T::LINK).cast::<Link>();
            debug_assert!((*link).next.get().is_null(), "linked twice");
            let last = (*ends).previous.get();
            (*link).previous.set(last);
            (*link).next.set(ends);
            (*last).next.set(link);
            (*ends).previous.set(link);
        }
    }

    fn links(&self) -> impl Iterator<Item = *const Link> {
        let ends = self.ends.cast_const();
        let mut link = ends;

        std::iter::from_fn(move || {
            link = unsafe { (*link).next.get() };
            (link != ends).then_some(link)
        })
    }

    pub(crate) fn count(&self) -> usize {
        self.links().count()
    }

    pub(crate) fn objects(&self) -> impl Iterator<Item = Rc<T>> {
        self.links().map(|link| unsafe {
            let object = link.byte_sub(T::LINK).cast::<T>();
            Rc::increment_strong_count(object);
            Rc::from_raw(object)
        })
    }
}

impl<T: Linked> Drop for Links<T> {
    fn drop(&mut self) {
        let mut link = self.ends.cast_const();

        while !link.is_null() {
            unsafe {
                (*link).previous.set(ptr::null());
                link = (*link).next.replace(ptr::null());
            }
        }

        drop(unsafe { Box::from_raw(self.ends) });
    }
}
