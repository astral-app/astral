use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use super::token_tables::image;
use super::token_tables::locate::Segment;
use crate::support::bytes::find;

const PART: usize = 1 << 20;
const READ: i32 = 1;

static ANSWERS: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);

/// Android keeps text before the code and iOS after it, so a name that exists is found early.
fn parts(bytes: &[u8], overlap: usize, backwards: bool) -> impl Iterator<Item = &[u8]> {
    let count = bytes.len().div_ceil(PART);

    (0..count).map(move |index| {
        let index = if backwards { count - 1 - index } else { index };
        let start = index * PART;

        &bytes[start..bytes.len().min(start + PART + overlap)]
    })
}

pub fn found_in(bytes: &[u8], name: &str, backwards: bool) -> bool {
    parts(bytes, name.len(), backwards).any(|part| find(part, name.as_bytes()).is_some())
}

fn readable(segment: &Segment) -> bool {
    !segment.holds_pointers && segment.protection & READ != 0
}

/// Whether Discord's Phoenix image holds a name, or `None` while the image is not loaded.
pub fn holds(name: &str) -> Option<bool> {
    let mut answers = ANSWERS.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(answer) = answers.as_ref().and_then(|answers| answers.get(name)) {
        return Some(*answer);
    }

    let held = image::phoenix()?
        .iter()
        .filter(|segment| readable(segment))
        .any(|segment| {
            let bytes =
                unsafe { std::slice::from_raw_parts(segment.start as *const u8, segment.len) };

            found_in(bytes, name, cfg!(target_vendor = "apple"))
        });
    answers
        .get_or_insert_with(HashMap::new)
        .insert(name.to_owned(), held);

    Some(held)
}
