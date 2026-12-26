use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

const GROWTHS: u32 = 40;
const SMALLEST: usize = 8 * 1024;

/// How often in a row a stored key got bigger.
#[derive(Default)]
struct Growth {
    size: usize,
    streak: u32,
    is_reported: bool,
}

type Keys = HashMap<(String, String), Growth>;

static KEYS: LazyLock<Mutex<Keys>> = LazyLock::new(Mutex::default);

impl Growth {
    fn saved(&mut self, size: usize) -> bool {
        self.streak = if size > self.size { self.streak + 1 } else { 0 };
        self.size = size;
        let grows = !self.is_reported && self.streak >= GROWTHS && size >= SMALLEST;
        self.is_reported |= grows;

        grows
    }
}

/// Whether this save shows that a key only ever grows. True once for each key.
pub fn grows(plugin: &str, key: &str, size: usize) -> bool {
    KEYS.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry((plugin.to_owned(), key.to_owned()))
        .or_default()
        .saved(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_only_grows_is_reported_once() {
        let mut growth = Growth::default();
        let reports = (1..=200).filter(|entry| growth.saved(entry * 400)).count();
        assert_eq!(reports, 1);
    }

    #[test]
    fn a_full_cache_and_small_counters_are_not() {
        let mut cache = Growth::default();
        assert!(!(1..=500_usize).any(|entry| cache.saved(entry.min(30) * 1000)));
        let mut counter = Growth::default();
        assert!(!(1..=500).any(|entry| counter.saved(entry)));
    }
}
