use std::collections::{BTreeMap, VecDeque};

/// The rows answered last: a full memory forgets only its oldest row.
pub(crate) struct RecentRows<K, V> {
    rows: BTreeMap<K, V>,
    order: VecDeque<K>,
}

impl<K: Copy + Ord, V> RecentRows<K, V> {
    pub(crate) const CAPACITY: usize = 512;

    pub(crate) const fn new() -> Self {
        Self {
            rows: BTreeMap::new(),
            order: VecDeque::new(),
        }
    }

    pub(crate) fn get(&self, row: &K) -> Option<&V> {
        self.rows.get(row)
    }

    pub(crate) fn remember(&mut self, row: K, answer: V) {
        if self.rows.insert(row, answer).is_some() {
            return;
        }

        self.order.push_back(row);

        if self.order.len() > Self::CAPACITY
            && let Some(oldest) = self.order.pop_front()
        {
            self.rows.remove(&oldest);
        }
    }

    pub(crate) fn change(&mut self, covered: impl Fn(&K) -> bool, change: impl Fn(&mut V)) {
        for (row, answer) in &mut self.rows {
            if covered(row) {
                change(answer);
            }
        }
    }

    pub(crate) fn forget(&mut self, covered: impl Fn(&K) -> bool) {
        self.rows.retain(|row, _| !covered(row));
        self.order.retain(|row| !covered(row));
    }

    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.order.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPACITY: usize = RecentRows::<usize, usize>::CAPACITY;

    fn filled(count: usize) -> RecentRows<usize, usize> {
        let mut rows = RecentRows::new();

        for row in 0..count {
            rows.remember(row, row);
        }

        rows
    }

    #[test]
    fn a_full_memory_drops_only_the_oldest_row() {
        let rows = filled(CAPACITY + 1);
        let forgotten = (0..=CAPACITY).filter(|row| rows.get(row).is_none()).count();
        assert_eq!((forgotten, rows.get(&0)), (1, None));
    }

    #[test]
    fn a_forgotten_row_that_returns_is_the_newest() {
        let mut rows = filled(CAPACITY);
        rows.forget(|row| *row == 0);
        rows.remember(0, 0);
        rows.remember(CAPACITY, CAPACITY);
        assert_eq!((rows.get(&0), rows.get(&1)), (Some(&0), None));
    }
}
