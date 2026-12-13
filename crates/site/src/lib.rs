pub mod highlight;
pub mod luals;
pub mod mdast_text;
pub mod mdx;
pub mod outline;
pub mod slug;
pub mod toml_json;

use std::cell::RefCell;

thread_local! {
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn text_at<'a>(pointer: *const u8, length: usize) -> &'a str {
    if pointer.is_null() || length == 0 {
        return "";
    }

    let bytes = unsafe { core::slice::from_raw_parts(pointer, length) };
    core::str::from_utf8(bytes).unwrap_or_default()
}

fn store(text: String) -> *const u8 {
    RESULT.with(|result| {
        let mut result = result.borrow_mut();
        *result = text.into_bytes();
        result.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn site_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_free(pointer: *mut u8, size: usize) {
    if !pointer.is_null() {
        drop(unsafe { Vec::from_raw_parts(pointer, 0, size) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn site_result_length() -> usize {
    RESULT.with(|result| result.borrow().len())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_toml(pointer: *const u8, length: usize) -> *const u8 {
    store(toml_json::parse(text_at(pointer, length)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_highlight(
    code: *const u8,
    code_length: usize,
    language: *const u8,
    language_length: usize,
) -> *const u8 {
    store(highlight::highlight(
        text_at(code, code_length),
        text_at(language, language_length),
    ))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_lua_library(
    source: *const u8,
    source_length: usize,
    file: *const u8,
    file_length: usize,
) -> *const u8 {
    store(luals::library_json(
        text_at(source, source_length),
        text_at(file, file_length),
    ))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_mdx(source: *const u8, source_length: usize) -> *const u8 {
    store(mdx::compile_json(text_at(source, source_length)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn site_doc_outline(
    body: *const u8,
    body_length: usize,
    key: *const u8,
    key_length: usize,
) -> *const u8 {
    store(outline::outline_json(
        text_at(body, body_length),
        text_at(key, key_length),
    ))
}
