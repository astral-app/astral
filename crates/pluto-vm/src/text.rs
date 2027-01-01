use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};
use std::cell::Cell;
use std::mem::MaybeUninit;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use crate::marks::{self, Marks};
use crate::origins::{self, Origin};

#[repr(C)]
struct Header {
    strong: AtomicUsize,
    length: u32,
    marks: Marks,
    origin: Cell<Origin>,
    hash: Cell<u64>,
}

const NOT_HASHED: u64 = 0;

#[repr(transparent)]
pub struct Str {
    header: NonNull<Header>,
}

fn layout_for(length: usize) -> Layout {
    let Ok(layout) =
        Layout::from_size_align(size_of::<Header>() + length + 1, align_of::<Header>())
    else {
        panic!("string of {length} bytes is too large");
    };

    layout
}

impl Str {
    /// Makes a string that carries the marks of the native call making it.
    pub fn filled_with(length: usize, fill: impl FnOnce(&mut [MaybeUninit<u8>])) -> Str {
        let text = Str::filled_with_marks(length, marks::current(), fill);
        origins::made(&text);

        text
    }

    pub fn filled_with_marks(
        length: usize,
        marks: Marks,
        fill: impl FnOnce(&mut [MaybeUninit<u8>]),
    ) -> Str {
        let Ok(stored_length) = u32::try_from(length) else {
            panic!("string of {length} bytes is too large");
        };

        let layout = layout_for(length);
        let raw = unsafe { alloc(layout) } as *mut Header;

        let Some(header) = NonNull::new(raw) else {
            handle_alloc_error(layout);
        };

        unsafe {
            header.as_ptr().write(Header {
                strong: AtomicUsize::new(1),
                length: stored_length,
                marks,
                origin: Cell::new(Origin::NONE),
                hash: Cell::new(NOT_HASHED),
            });
            let bytes = std::slice::from_raw_parts_mut(raw.add(1) as *mut MaybeUninit<u8>, length);
            fill(bytes);
            (raw.add(1) as *mut u8).add(length).write(0);
        }

        crate::memory::grew(layout.size());

        Str { header }
    }

    fn header(&self) -> &Header {
        unsafe { self.header.as_ref() }
    }

    #[inline(always)]
    pub fn marks(this: &Str) -> Marks {
        this.header().marks
    }

    /// The note that tells where the text came from.
    #[inline(always)]
    pub fn origin(this: &Str) -> Origin {
        this.header().origin.get()
    }

    #[cfg(feature = "origins")]
    pub(crate) fn set_origin(this: &Str, origin: Origin) {
        this.header().origin.set(origin);
    }

    /// The same text with `marks` added. The original keeps its own.
    pub fn with_marks(this: &Str, marks: Marks) -> Str {
        let marks = Str::marks(this) | marks;

        if marks == Str::marks(this) {
            return this.clone();
        }

        marks::used();
        let copy = Str::copied(this, marks);
        copy.header().origin.set(Str::origin(this));

        copy
    }

    pub(crate) fn copied(bytes: &[u8], marks: Marks) -> Str {
        Str::filled_with_marks(bytes.len(), marks, |slots| {
            for (slot, byte) in slots.iter_mut().zip(bytes) {
                slot.write(*byte);
            }
        })
    }

    pub fn ptr_eq(left: &Str, right: &Str) -> bool {
        left.header == right.header
    }

    /// Points at the bytes, which a zero byte outside the length follows.
    pub fn as_ptr(this: &Str) -> *const u8 {
        unsafe { this.header.as_ptr().add(1) as *const u8 }
    }

    /// The hash tables use, worked out once for each string.
    #[inline(always)]
    pub fn table_hash(this: &Str) -> u64 {
        let known = this.header().hash.get();

        if known != NOT_HASHED {
            return known;
        }

        let hash = crate::table::hash_bytes(this);
        this.header().hash.set(hash);
        hash
    }

    pub fn strong_count(this: &Str) -> usize {
        this.header().strong.load(Relaxed)
    }

    /// Lets every thread use the string from now on. It is never freed.
    pub(crate) fn share(this: &Str) {
        Str::table_hash(this);
        this.header()
            .strong
            .store(crate::shared::SHARED_COUNT, Relaxed);
    }
}

impl Clone for Str {
    #[inline(always)]
    fn clone(&self) -> Str {
        crate::shared::retain(&self.header().strong);

        Str {
            header: self.header,
        }
    }
}

impl Drop for Str {
    #[inline(always)]
    fn drop(&mut self) {
        if crate::shared::release(&self.header().strong) {
            release(self.header);
        }
    }
}

#[cold]
#[inline(never)]
fn release(header: NonNull<Header>) {
    unsafe {
        let layout = layout_for(header.as_ref().length as usize);
        crate::memory::shrank(layout.size());
        dealloc(header.as_ptr() as *mut u8, layout);
    }
}

impl std::ops::Deref for Str {
    type Target = [u8];

    #[inline(always)]
    fn deref(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(Str::as_ptr(self), self.header().length as usize) }
    }
}

impl AsRef<[u8]> for Str {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl std::borrow::Borrow<[u8]> for Str {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl From<&[u8]> for Str {
    fn from(bytes: &[u8]) -> Str {
        let text = Str::copied(bytes, marks::current());
        origins::made(&text);

        text
    }
}

impl From<Vec<u8>> for Str {
    fn from(bytes: Vec<u8>) -> Str {
        Str::from(&bytes[..])
    }
}

impl From<&Vec<u8>> for Str {
    fn from(bytes: &Vec<u8>) -> Str {
        Str::from(&bytes[..])
    }
}

impl From<&str> for Str {
    fn from(text: &str) -> Str {
        Str::from(text.as_bytes())
    }
}

impl From<String> for Str {
    fn from(text: String) -> Str {
        Str::from(text.as_bytes())
    }
}

impl<const N: usize> From<&[u8; N]> for Str {
    fn from(bytes: &[u8; N]) -> Str {
        Str::from(&bytes[..])
    }
}

impl PartialEq for Str {
    fn eq(&self, other: &Str) -> bool {
        Str::ptr_eq(self, other) || self[..] == other[..]
    }
}

impl Eq for Str {}

impl std::hash::Hash for Str {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self[..].hash(state);
    }
}

impl PartialOrd for Str {
    fn partial_cmp(&self, other: &Str) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Str {
    fn cmp(&self, other: &Str) -> std::cmp::Ordering {
        self[..].cmp(&other[..])
    }
}

impl std::fmt::Debug for Str {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{:?}", String::from_utf8_lossy(self))
    }
}

impl Default for Str {
    fn default() -> Str {
        Str::from(&b""[..])
    }
}
