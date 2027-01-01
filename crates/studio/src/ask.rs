#[cfg(target_arch = "wasm32")]
use std::ffi::{CStr, CString, c_char};

use serde_json::Value;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "studio")]
unsafe extern "C" {
    fn ask(question: *const c_char) -> *mut c_char;
    #[cfg(feature = "preview")]
    fn face(weight: u32, italic: u32, length: *mut usize) -> *mut u8;
}

#[cfg(not(target_arch = "wasm32"))]
pub fn ask_page(_question: &Value) -> Value {
    Value::Null
}

#[cfg(target_arch = "wasm32")]
pub fn ask_page(question: &Value) -> Value {
    let Ok(question) = CString::new(question.to_string()) else {
        return Value::Null;
    };

    let answer = unsafe { ask(question.as_ptr()) };

    if answer.is_null() {
        return Value::Null;
    }

    let text = unsafe { CStr::from_ptr(answer) }
        .to_string_lossy()
        .into_owned();
    unsafe { super::studio_free(answer.cast(), text.len() + 1) };

    serde_json::from_str(&text).unwrap_or(Value::Null)
}

/// A font file the page has loaded for the phone's text.
#[cfg(all(target_arch = "wasm32", feature = "preview"))]
pub fn page_face(weight: u16, italic: bool) -> Option<Vec<u8>> {
    let mut length = 0;
    let bytes = unsafe { face(weight.into(), italic.into(), &raw mut length) };

    (!bytes.is_null()).then(|| unsafe { Vec::from_raw_parts(bytes, length, length) })
}
