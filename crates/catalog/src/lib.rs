pub mod listing;

use std::cell::RefCell;

thread_local! {
    static ADDONS: RefCell<Vec<listing::Addon>> = const { RefCell::new(Vec::new()) };
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn bytes_at<'a>(pointer: *const u8, length: usize) -> &'a [u8] {
    if pointer.is_null() || length == 0 {
        return &[];
    }

    unsafe { core::slice::from_raw_parts(pointer, length) }
}

fn store(text: String) -> *const u8 {
    RESULT.with(|result| {
        let mut result = result.borrow_mut();
        *result = text.into_bytes();
        result.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn catalog_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn catalog_free(pointer: *mut u8, size: usize) {
    if !pointer.is_null() {
        drop(unsafe { Vec::from_raw_parts(pointer, 0, size) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn catalog_result_length() -> usize {
    RESULT.with(|result| result.borrow().len())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn catalog_load(pointer: *const u8, length: usize) -> usize {
    let addons: Vec<listing::Addon> =
        serde_json::from_slice(bytes_at(pointer, length)).unwrap_or_default();
    let count = addons.len();
    ADDONS.with(|stored| *stored.borrow_mut() = addons);
    count
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn catalog_list(pointer: *const u8, length: usize) -> *const u8 {
    let Ok(query) = serde_json::from_slice::<listing::Query>(bytes_at(pointer, length)) else {
        return store("[]".into());
    };

    let found = ADDONS.with(|addons| listing::list(&addons.borrow(), &query));
    store(serde_json::to_string(&found).unwrap_or_else(|_| "[]".into()))
}
