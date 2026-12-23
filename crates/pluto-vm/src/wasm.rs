use std::alloc::{Layout, alloc, dealloc};

#[unsafe(no_mangle)]
pub extern "C" fn pluto_alloc(length: usize) -> *mut u8 {
    if length == 0 {
        return std::ptr::NonNull::dangling().as_ptr();
    }
    match Layout::array::<u8>(length) {
        Ok(layout) => unsafe { alloc(layout) },
        Err(_) => std::ptr::null_mut(),
    }
}

/// # Safety
/// `pointer` must come from `pluto_alloc` with the same `length`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pluto_free(pointer: *mut u8, length: usize) {
    if length == 0 || pointer.is_null() {
        return;
    }
    if let Ok(layout) = Layout::array::<u8>(length) {
        unsafe { dealloc(pointer, layout) };
    }
}

/// # Safety
/// `source` must point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pluto_run(source: *const u8, length: usize) -> u64 {
    let source = unsafe { std::slice::from_raw_parts(source, length) };
    let output = crate::run_to_string(source, "=pluto").into_bytes();
    let size = output.len();
    let pointer = pluto_alloc(size);

    if pointer.is_null() {
        return 0;
    }

    unsafe { std::ptr::copy_nonoverlapping(output.as_ptr(), pointer, size) };
    ((pointer as u64) << 32) | size as u64
}
