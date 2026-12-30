//! Says what will and won't work in a signed astral `.ipa`, before anyone installs it. The website runs it in the
//! browser, where the file stays.

use std::cell::RefCell;

use serde::Serialize;

mod archive;
pub mod executable;
pub mod inspect;
pub mod source;

pub use inspect::{Finding, Level, OPEN_IN_ASTRAL, Report, inspect, is_own_extension};
pub use source::{PartialFile, Wanted};

thread_local! {
    static FILE: RefCell<PartialFile> = RefCell::default();
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Wants(Wanted),
    Report(Report),
    Failed(String),
}

/// Goes as far as the parts of the file that are here allow.
pub fn step(file: &PartialFile, now: u64) -> Step {
    let checked = inspect(file.reader(), now);

    match (file.take_wanted(), checked) {
        (Some(wanted), _) => Step::Wants(wanted),
        (None, Ok(report)) => Step::Report(report),
        (None, Err(problem)) => Step::Failed(problem),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_alloc(size: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(size);
    let pointer = buffer.as_mut_ptr();
    core::mem::forget(buffer);
    pointer
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_open(length: f64) {
    FILE.with(|file| *file.borrow_mut() = PartialFile::new(length as u64));
}

/// Takes over the `length` bytes at `pointer`, which `app_check_alloc` gave out for exactly that many.
///
/// # Safety
/// `pointer` comes from `app_check_alloc(length)`, is filled, and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn app_check_supply(offset: f64, pointer: *mut u8, length: usize) {
    let bytes = unsafe { Vec::from_raw_parts(pointer, length, length) };
    FILE.with(|file| file.borrow().supply(offset as u64, bytes));
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_step(now: f64) -> *const u8 {
    let step = FILE.with(|file| step(&file.borrow(), now as u64));
    RESULT.with(|result| {
        *result.borrow_mut() = serde_json::to_vec(&step).unwrap_or_default();
        result.borrow().as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_result_length() -> usize {
    RESULT.with(|result| result.borrow().len())
}
