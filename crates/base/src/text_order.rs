use std::cmp::Ordering;
use std::sync::{Mutex, PoisonError};

use icu_collator::options::CollatorOptions;
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};
use icu_normalizer::ComposingNormalizerBorrowed;

use crate::locale_format::locale;

struct Known {
    tag: String,
    collator: CollatorBorrowed<'static>,
}

static COLLATOR: Mutex<Option<Known>> = Mutex::new(None);

/// `text` without differences in capitals or in how accents are stored, for comparing and searching in any language.
/// It is not for showing: `ß` becomes `ss`, and the length can change.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }

    let normalizer = ComposingNormalizerBorrowed::new_nfc();

    let folded: String = normalizer
        .normalize_iter(text.chars())
        .flat_map(char::to_uppercase)
        .flat_map(char::to_lowercase)
        .collect();

    normalizer.normalize(&folded).into_owned()
}

fn collator(tag: &str) -> Option<CollatorBorrowed<'static>> {
    let mut preferences = CollatorPreferences::from(&locale(tag));
    preferences.numeric_ordering = Some(CollationNumericOrdering::True);

    Collator::try_new(preferences, CollatorOptions::default()).ok()
}

/// Orders two texts the way readers of the language `tag` expect, with `2` before `10`.
pub fn compare(tag: &str, left: &str, right: &str) -> Ordering {
    let mut known = COLLATOR.lock().unwrap_or_else(PoisonError::into_inner);

    if known.as_ref().is_none_or(|known| known.tag != tag) {
        *known = collator(tag).map(|collator| Known {
            tag: tag.to_owned(),
            collator,
        });
    }

    known.as_ref().map_or_else(
        || fold(left).cmp(&fold(right)),
        |known| known.collator.compare(left, right),
    )
}
