use std::cell::RefCell;

thread_local! {
    static ANSWER: RefCell<String> = const { RefCell::new(String::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn projects_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    pointer
}

/// # Safety
/// `pointer` holds `size` bytes of UTF-8 in a buffer of that size from [`projects_alloc`], which this frees.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn projects_ask(pointer: *mut u8, size: usize) -> *const u8 {
    let question = unsafe { Vec::from_raw_parts(pointer, size, size) };
    let answered = crate::answer(&String::from_utf8_lossy(&question));

    ANSWER.with(|answer| {
        let mut answer = answer.borrow_mut();
        *answer = answered;
        answer.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn projects_answer_length() -> usize {
    ANSWER.with(|answer| answer.borrow().len())
}
