use std::cell::Cell;

const KEPT_FREE: usize = 128 * 1024;
const ADDRESS_BITS: usize = usize::MAX >> 8;
const UNKNOWN: usize = usize::MAX;

thread_local! {
    static FLOOR: Cell<usize> = const { Cell::new(UNKNOWN) };
}

/// Where this thread's stack is now. It grows down.
#[inline(always)]
pub fn here() -> usize {
    let marker = std::mem::MaybeUninit::<u8>::uninit();
    std::hint::black_box(marker.as_ptr()).addr() & ADDRESS_BITS
}

/// The lowest place in this thread's stack where another call may start, or 0 if that is unknown.
/// What is below it is for the native functions that don't call back.
pub fn floor() -> usize {
    let known = FLOOR.get();

    if known != UNKNOWN {
        return known;
    }

    let floor = match lowest() {
        Some((lowest, size)) => (lowest & ADDRESS_BITS) + KEPT_FREE.min(size / 2),
        None => 0,
    };

    FLOOR.set(floor);
    floor
}

/// Whether another call could run out of this thread's stack.
#[inline(always)]
pub fn is_short() -> bool {
    here() < floor()
}

#[cfg(all(target_vendor = "apple", not(miri)))]
fn lowest() -> Option<(usize, usize)> {
    let (highest, size) = unsafe {
        let thread = libc::pthread_self();
        (
            libc::pthread_get_stackaddr_np(thread).addr(),
            libc::pthread_get_stacksize_np(thread),
        )
    };

    Some((highest.checked_sub(size)?, size))
}

#[cfg(all(any(target_os = "linux", target_os = "android"), not(miri)))]
fn lowest() -> Option<(usize, usize)> {
    let mut attributes = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    let mut lowest = std::ptr::null_mut();
    let mut size = 0;

    let is_known = unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), attributes.as_mut_ptr()) != 0 {
            return None;
        }

        let found = libc::pthread_attr_getstack(attributes.as_ptr(), &mut lowest, &mut size);
        libc::pthread_attr_destroy(attributes.as_mut_ptr());
        found == 0
    };

    is_known.then(|| (lowest.addr(), size))
}

/// The linker puts the stack in front of everything else, so running out of it traps.
#[cfg(all(target_family = "wasm", not(miri)))]
fn lowest() -> Option<(usize, usize)> {
    Some((0, 1 << 20))
}

#[cfg(any(
    miri,
    not(any(
        target_vendor = "apple",
        target_os = "linux",
        target_os = "android",
        target_family = "wasm"
    ))
))]
fn lowest() -> Option<(usize, usize)> {
    None
}
