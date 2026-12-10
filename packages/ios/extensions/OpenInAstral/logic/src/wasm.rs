use std::alloc::{Layout, alloc, dealloc};

const ALIGNMENT: usize = 1;

fn layout(length: usize) -> Option<Layout> {
    Layout::from_size_align(length.max(1), ALIGNMENT).ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn astral_alloc(length: usize) -> *mut u8 {
    layout(length).map_or(std::ptr::null_mut(), |layout| unsafe { alloc(layout) })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_free(pointer: *mut u8, length: usize) {
    if let Some(layout) = layout(length)
        && !pointer.is_null()
    {
        unsafe { dealloc(pointer, layout) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_handle(pointer: *const u8, length: usize) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(pointer, length) };
    let reply = crate::request::handle(&String::from_utf8_lossy(input))
        .into_bytes()
        .into_boxed_slice();
    let reply_length = reply.len();
    let reply_pointer = Box::into_raw(reply).cast::<u8>();
    ((reply_pointer as usize as u64) << 32) | reply_length as u64
}
