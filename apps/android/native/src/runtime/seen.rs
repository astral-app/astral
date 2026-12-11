use std::borrow::Borrow;
use std::collections::HashSet;
use std::hash::Hash;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Seen<T>(Mutex<Option<HashSet<T>>>);

impl<T: Eq + Hash> Seen<T> {
    pub const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn set(&self) -> MutexGuard<'_, Option<HashSet<T>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn first(&self, key: T) -> bool {
        self.set().get_or_insert_with(HashSet::new).insert(key)
    }

    pub fn contains<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> bool
    where
        T: Borrow<Q>,
    {
        self.set().as_ref().is_some_and(|keys| keys.contains(key))
    }

    pub fn forget<Q: Eq + Hash + ?Sized>(&self, key: &Q)
    where
        T: Borrow<Q>,
    {
        if let Some(keys) = self.set().as_mut() {
            keys.remove(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Seen;

    #[test]
    fn first_is_true_once_until_forgotten() {
        let seen = Seen::new();
        assert!(!seen.contains(&1));
        assert!(seen.first(1));
        assert!(!seen.first(1));
        assert!(seen.contains(&1));
        seen.forget(&1);
        assert!(seen.first(1));
    }
}
