use std::cell::RefCell;

thread_local! {
    static PROBLEM: RefCell<String> = const { RefCell::new(String::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn shader_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    pointer
}

/// # Safety
/// `pointer` holds `size` bytes of UTF-8 in a buffer of that size from [`shader_alloc`], which this frees.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn shader_check(pointer: *mut u8, size: usize) -> *const u8 {
    let paint = unsafe { Vec::from_raw_parts(pointer, size, size) };
    let found = crate::problem(&String::from_utf8_lossy(&paint)).unwrap_or_default();

    PROBLEM.with(|problem| {
        let mut problem = problem.borrow_mut();
        *problem = found;
        problem.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shader_problem_length() -> usize {
    PROBLEM.with(|problem| problem.borrow().len())
}
