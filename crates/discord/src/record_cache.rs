use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

const FRESHNESS: Duration = Duration::from_secs(30);
const MISS_FRESHNESS: Duration = Duration::from_secs(2);
const MAX_RECORDS: usize = 8192;
const MAX_BYTES: usize = 16 << 20;
const DROPPED_AT_ONCE: usize = 4;
const SECOND_CHANCES: usize = 8;

struct Kept {
    since: Instant,
    value: Arc<Value>,
    bytes: usize,
    was_read: bool,
}

impl Kept {
    fn is_fresh(&self, now: Instant) -> bool {
        let freshness = if self.value.is_null() {
            MISS_FRESHNESS
        } else {
            FRESHNESS
        };

        now.saturating_duration_since(self.since) <= freshness
    }
}

/// What was read from Discord's store in the last seconds. The oldest records leave first, but one that was read
/// since it was last passed over stays longer, as the servers and members of the open channel are.
#[derive(Default)]
pub(crate) struct RecordCache {
    records: HashMap<Arc<str>, Kept>,
    order: VecDeque<(Instant, Arc<str>)>,
    bytes: usize,
}

impl RecordCache {
    pub(crate) fn holds(&self, key: &str) -> bool {
        self.records
            .get(key)
            .is_some_and(|kept| kept.is_fresh(Instant::now()))
    }

    pub(crate) fn read(&mut self, key: &str) -> Option<Arc<Value>> {
        let kept = self
            .records
            .get_mut(key)
            .filter(|kept| kept.is_fresh(Instant::now()))?;
        kept.was_read = true;

        Some(Arc::clone(&kept.value))
    }

    pub(crate) fn insert(&mut self, key: String, value: Arc<Value>) {
        self.insert_at(key, value, Instant::now());
    }

    fn insert_at(&mut self, key: String, value: Arc<Value>, now: Instant) {
        self.forget(&key);
        self.drop_expired(now);
        let bytes = key.len() + size_of::<Kept>() + weight(&value);
        self.make_room(bytes);
        let key: Arc<str> = key.into();
        self.order.push_back((now, Arc::clone(&key)));
        self.bytes += bytes;
        self.records.insert(
            key,
            Kept {
                since: now,
                value,
                bytes,
                was_read: false,
            },
        );
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn stats(&self) -> Value {
        json!({ "records": self.records.len(), "bytes": self.bytes })
    }

    fn forget(&mut self, key: &str) {
        if let Some(gone) = self.records.remove(key) {
            self.bytes -= gone.bytes;
        }
    }

    fn drop_expired(&mut self, now: Instant) {
        for _ in 0..DROPPED_AT_ONCE {
            let Some((since, key)) = self.order.front() else {
                return;
            };

            let current = self.records.get(key).filter(|kept| kept.since == *since);

            if current.is_some_and(|kept| kept.is_fresh(now)) {
                return;
            }

            let is_current = current.is_some();

            if let Some((_, key)) = self.order.pop_front()
                && is_current
            {
                self.forget(&key);
            }
        }
    }

    fn make_room(&mut self, bytes: usize) {
        let mut chances = SECOND_CHANCES;

        while self.records.len() >= MAX_RECORDS || self.bytes + bytes > MAX_BYTES {
            let Some((since, key)) = self.order.pop_front() else {
                return;
            };

            let Some(kept) = self
                .records
                .get_mut(&key)
                .filter(|kept| kept.since == since)
            else {
                continue;
            };

            if kept.was_read && chances > 0 {
                kept.was_read = false;
                chances -= 1;
                self.order.push_back((since, key));
                continue;
            }

            self.forget(&key);
        }
    }
}

fn weight(value: &Value) -> usize {
    size_of::<Value>()
        + match value {
            Value::String(text) => text.len(),
            Value::Array(items) => items.iter().map(weight).sum(),
            Value::Object(fields) => fields_weight(fields),
            _ => 0,
        }
}

fn fields_weight(fields: &Map<String, Value>) -> usize {
    fields
        .iter()
        .map(|(name, value)| size_of::<String>() + name.len() + weight(value))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOKUPS: usize = 20_000;

    fn user(index: usize) -> (String, Arc<Value>) {
        (
            format!("user:{index}"),
            Arc::new(json!({ "id": index.to_string(), "username": "someone" })),
        )
    }

    fn weighed(cache: &RecordCache) -> usize {
        cache.records.values().map(|kept| kept.bytes).sum()
    }

    #[test]
    fn many_lookups_in_a_moment_stay_under_the_limit() {
        let mut cache = RecordCache::default();
        let now = Instant::now();

        for index in 0..LOOKUPS {
            let (key, value) = user(index);
            cache.insert_at(key, value, now);
        }

        assert_eq!(cache.records.len(), MAX_RECORDS);
        assert_eq!(cache.order.len(), MAX_RECORDS);
        assert_eq!(cache.bytes, weighed(&cache));
        assert!(cache.records.contains_key("user:19999"));
        assert!(!cache.records.contains_key("user:0"));
    }

    #[test]
    fn large_records_stay_under_the_byte_limit() {
        let mut cache = RecordCache::default();
        let now = Instant::now();
        let large = Arc::new(json!({ "roles": "r".repeat(1 << 20) }));

        for index in 0..64 {
            cache.insert_at(format!("guild:{index}"), Arc::clone(&large), now);
        }

        assert!(cache.bytes <= MAX_BYTES);
        assert_eq!(cache.records.len(), 15);
        assert_eq!(cache.bytes, weighed(&cache));
    }

    #[test]
    fn expired_records_leave_a_few_at_a_time() {
        let mut cache = RecordCache::default();
        let start = Instant::now();

        for index in 0..40 {
            let (key, value) = user(index);
            cache.insert_at(key, value, start);
        }

        let later = start + FRESHNESS + Duration::from_secs(1);

        for (step, index) in (100..113).enumerate() {
            let (key, value) = user(index);
            cache.insert_at(key, value, later);
            let left = 40_usize.saturating_sub((step + 1) * DROPPED_AT_ONCE);
            assert_eq!(cache.records.len(), left + step + 1);
        }
    }

    #[test]
    fn a_record_in_use_outlives_newer_ones_that_nobody_read() {
        let mut cache = RecordCache::default();
        let now = Instant::now();
        cache.insert_at("guild:open".into(), Arc::new(json!({ "id": "open" })), now);

        for index in 0..LOOKUPS {
            assert!(cache.read("guild:open").is_some(), "after {index}");
            let (key, value) = user(index);
            cache.insert_at(key, value, now);
        }

        assert_eq!(cache.records.len(), MAX_RECORDS);
    }

    #[test]
    fn a_record_read_again_replaces_the_old_one() {
        let mut cache = RecordCache::default();
        let start = Instant::now();
        let miss = start - MISS_FRESHNESS - Duration::from_secs(1);
        cache.insert_at("user:1".into(), Arc::new(Value::Null), miss);
        assert!(!cache.holds("user:1"));
        cache.insert_at("user:1".into(), Arc::new(json!({ "id": "1" })), start);
        assert!(cache.holds("user:1"));
        assert_eq!(cache.records.len(), 1);
        assert_eq!(cache.bytes, weighed(&cache));
    }
}
