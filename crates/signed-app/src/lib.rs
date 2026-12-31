//! Says what will and won't work in a signed astral `.ipa`, before anyone installs it. The website runs it in the
//! browser, where the file stays.

use std::cell::RefCell;

use astral_ipa_recipe::Recipe;
use serde::Serialize;

mod archive;
pub mod comparison;
pub mod executable;
pub mod inspect;
mod program_header;
pub mod source;

pub use comparison::{Change, Comparing, Comparison, release_key, signed_recipe};
pub use inspect::{Finding, Level, OPEN_IN_ASTRAL, Report, inspect, is_own_extension};
pub use source::{PartialFile, Wanted};

thread_local! {
    static FILE: RefCell<PartialFile> = RefCell::default();
    static RECIPES: RefCell<Vec<Recipe>> = const { RefCell::new(Vec::new()) };
    static COMPARING: RefCell<Option<Comparing>> = const { RefCell::new(None) };
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Wants(Wanted),
    Report(Report),
    Compared(Comparison),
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

/// Goes on comparing the file with its release, as far as the parts that are here allow.
pub fn compare_step(file: &PartialFile, comparing: &mut Comparing) -> Step {
    let compared = comparing.go_on(file.reader());
    file.forget_before(comparing.position());

    match (file.take_wanted(), compared) {
        (Some(wanted), _) => Step::Wants(wanted),
        (None, Ok(comparison)) => Step::Compared(comparison),
        (None, Err(problem)) => Step::Failed(problem),
    }
}

/// Reads an offered recipe: the name of the IPA, the signature, then the recipe itself, each on a line of its own.
fn offered_recipe(offer: &[u8]) -> Option<Recipe> {
    let mut parts = offer.splitn(3, |byte| *byte == b'\n');
    let name = std::str::from_utf8(parts.next()?).ok()?;
    let signature = std::str::from_utf8(parts.next()?).ok()?;

    signed_recipe(release_key(), name, parts.next()?, signature)
}

fn answer(step: &Step) -> *const u8 {
    RESULT.with(|result| {
        *result.borrow_mut() = serde_json::to_vec(step).unwrap_or_default();
        result.borrow().as_ptr()
    })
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
    COMPARING.set(None);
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
    answer(&step)
}

/// Takes a signed recipe to compare the file with, and says whether astral's key signed it.
///
/// # Safety
/// `pointer` comes from `app_check_alloc(length)`, is filled, and isn't used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn app_check_offer(pointer: *mut u8, length: usize) -> bool {
    let offer = unsafe { Vec::from_raw_parts(pointer, length, length) };
    let recipe = offered_recipe(&offer);
    let signed = recipe.is_some();
    RECIPES.with(|recipes| recipes.borrow_mut().extend(recipe));

    signed
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_compare() -> *const u8 {
    let step = COMPARING.with(|comparing| {
        let mut comparing = comparing.borrow_mut();
        let comparing = comparing.get_or_insert_with(|| Comparing::with(RECIPES.take()));
        FILE.with(|file| compare_step(&file.borrow(), comparing))
    });
    answer(&step)
}

#[unsafe(no_mangle)]
pub extern "C" fn app_check_result_length() -> usize {
    RESULT.with(|result| result.borrow().len())
}
