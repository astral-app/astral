use crate::text::Str;
use crate::value::Kind;
use std::cell::Cell;

use hashbrown::HashTable;

use std::mem::ManuallyDrop;

use crate::packed::{KEPT_CAPACITY, PackedArray};
use crate::shared::Hint;
use crate::value::{TableRef, Value, float_to_int};

const MULTIPLIER: u64 = 0x9E37_79B9_7F4A_7C15;
const BOOL_SEED: u64 = 0xB01;
const FLOAT_SEED: u64 = 0xF10A7;
const OBJECT_SEED: u64 = 0x0B1E;

#[derive(Default)]
pub struct Table {
    array: PackedArray,
    slots: HashTable<usize>,
    entries: Vec<Entry>,
    holes: usize,
    absent: Cell<u8>,
    trimmed: usize,
    /// Whether every key was removed, so a loop that removed them may still ask for the next one.
    emptied: bool,
    /// A place where the list ended, for a list that lives with the other keys.
    border: Cell<i64>,
    pub meta: Option<TableRef>,
}

impl Drop for Table {
    fn drop(&mut self) {
        crate::memory::shrank(self.entry_bytes());
        release_entries(&mut self.entries);

        if let Some(meta) = self.meta.take() {
            Value::Table(meta).release();
        }
    }
}

fn release_entries(entries: &mut Vec<Entry>) {
    let length = entries.len();

    unsafe {
        entries.set_len(0);

        for (key, value, _) in std::slice::from_raw_parts(entries.as_ptr(), length) {
            if !key.is_scalar() {
                std::ptr::read(key).release();
            }

            if !value.is_scalar() {
                std::ptr::read(value).release();
            }
        }
    }
}

const SMALL_TABLE: usize = 8;

/// A full list is left as it is when at least one in this many places is used.
const SPARSE: usize = 4;

#[cfg_attr(
    not(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    )),
    allow(dead_code)
)]
pub(crate) struct TableOffsets {
    pub array_values: usize,
    pub entries: usize,
    pub absent: usize,
    pub meta: usize,
}

#[cfg_attr(
    not(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    )),
    allow(dead_code)
)]
type Entry = (Value, Value, u64);

impl Table {
    #[inline(always)]
    fn entry_bytes(&self) -> usize {
        self.entries.capacity() * size_of::<Entry>()
    }

    #[inline(always)]
    fn make_room(&mut self) {
        if self.entries.len() == self.entries.capacity() {
            self.grow_entries();
        }
    }

    #[cold]
    fn grow_entries(&mut self) {
        let before = self.entry_bytes();
        self.entries.reserve(1);
        crate::memory::resized(before, self.entry_bytes());
    }

    /// How many places a walk over the table looks at.
    pub(crate) fn places(&self) -> usize {
        self.array.len() + self.entries.len()
    }

    /// The bytes this table holds itself, without what its keys and values point to.
    pub(crate) fn bytes(&self) -> usize {
        crate::sizes::TABLE
            + self.array.bytes()
            + self.entry_bytes()
            + self.slots.capacity() * crate::sizes::POINTER
    }

    #[cfg(all(
        target_arch = "aarch64",
        any(target_os = "macos", target_os = "linux", target_os = "android")
    ))]
    pub(crate) const OFFSETS: TableOffsets = TableOffsets {
        array_values: std::mem::offset_of!(Table, array) + PackedArray::VALUES_OFFSET,
        entries: std::mem::offset_of!(Table, entries),
        absent: std::mem::offset_of!(Table, absent),
        meta: std::mem::offset_of!(Table, meta),
    };
}

pub(crate) const ABSENT_INDEX: u8 = 1;
pub(crate) const ABSENT_NEWINDEX: u8 = 2;
pub(crate) const ABSENT_LEN: u8 = 4;

fn finish(mut hash: u64) -> u64 {
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(MULTIPLIER);
    hash ^ (hash >> 32)
}

fn combine(hash: u64, word: u64) -> u64 {
    (hash.rotate_left(5) ^ word).wrapping_mul(MULTIPLIER)
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = bytes.len() as u64;
    let (chunks, rest) = bytes.as_chunks::<8>();

    for chunk in chunks {
        hash = combine(hash, u64::from_le_bytes(*chunk));
    }

    let mut tail = [0; 8];
    tail[..rest.len()].copy_from_slice(rest);
    finish(combine(hash, u64::from_le_bytes(tail)))
}

/// Where a key would be in the array part. Keys that can't be there get a place past any end.
#[inline(always)]
fn array_position(index: i64) -> usize {
    usize::try_from((index as u64).wrapping_sub(1)).unwrap_or(usize::MAX)
}

fn normalized(key: &Value) -> Value {
    match key.kind() {
        Kind::Float(float) => match float_to_int(float) {
            Some(int) => Value::Int(int),
            None => key.clone(),
        },
        _ => key.clone(),
    }
}

pub fn hash_key(key: &Value) -> Option<u64> {
    Some(match key.kind() {
        Kind::Nil => return None,
        Kind::Bool(flag) => finish(BOOL_SEED + u64::from(flag)),
        Kind::Int(int) => finish(int as u64),
        Kind::Float(float) if float.is_nan() => return None,
        Kind::Float(float) => match float_to_int(float) {
            Some(int) => finish(int as u64),
            None => finish(float.to_bits() ^ FLOAT_SEED),
        },
        Kind::Str(text) => Str::table_hash(&text),
        _ => finish(key.identity() as u64 ^ OBJECT_SEED),
    })
}

#[inline(always)]
fn same_key(stored: &Value, key: &Value) -> bool {
    if stored.same_str(key) {
        return true;
    }

    same_key_slowly(stored, key)
}

#[cold]
#[inline(never)]
fn same_key_slowly(stored: &Value, key: &Value) -> bool {
    match (stored.kind(), key.kind()) {
        (Kind::Str(left), Kind::Str(right)) => left[..] == right[..],
        (Kind::Int(left), Kind::Int(right)) => left == right,
        (Kind::Float(left), Kind::Float(right)) => left.to_bits() == right.to_bits(),
        (Kind::Bool(left), Kind::Bool(right)) => left == right,
        _ => stored.identity() != 0 && stored.raw_equals(key),
    }
}

impl Table {
    pub fn with_capacity(array: usize, hash: usize) -> Table {
        crate::memory::grew(hash * size_of::<Entry>());

        Table {
            array: PackedArray::with_capacity(array),
            slots: if hash > SMALL_TABLE {
                HashTable::with_capacity(hash)
            } else {
                HashTable::new()
            },
            entries: Vec::with_capacity(hash),
            holes: 0,
            absent: Cell::new(0),
            trimmed: 0,
            emptied: false,
            border: Cell::new(0),
            meta: None,
        }
    }

    #[inline(always)]
    fn slot(&self, key: &Value, hash: u64) -> Option<usize> {
        if self.entries.len() <= SMALL_TABLE {
            return self
                .entries
                .iter()
                .position(|entry| entry.2 == hash && same_key(&entry.0, key));
        }

        self.indexed_slot(key, hash)
    }

    #[inline(never)]
    fn indexed_slot(&self, key: &Value, hash: u64) -> Option<usize> {
        self.slots
            .find(hash, |&slot| same_key(&self.entries[slot].0, key))
            .copied()
    }

    #[inline(always)]
    pub(crate) fn insert_absent_small(
        &mut self,
        key: &Value,
        hash: u64,
        value: Value,
    ) -> Result<usize, Value> {
        if value.is_nil() || !self.surely_lacks_hash(hash) {
            return Err(value);
        }

        let slot = self.entries.len();

        if slot >= SMALL_TABLE {
            return Err(value);
        }

        self.absent.set(0);
        self.emptied = false;
        self.make_room();
        self.entries.push((key.clone(), value, hash));
        Ok(slot)
    }

    #[inline(always)]
    pub(crate) fn surely_lacks_hash(&self, hash: u64) -> bool {
        self.entries.len() <= SMALL_TABLE && self.entries.iter().all(|entry| entry.2 != hash)
    }

    fn index_slots(&mut self) {
        self.slots.clear();

        if self.entries.len() <= SMALL_TABLE {
            return;
        }

        let entries = &self.entries;

        for (slot, entry) in entries.iter().enumerate() {
            self.slots
                .insert_unique(entry.2, slot, |&existing| entries[existing].2);
        }
    }

    pub fn get(&self, key: &Value) -> Value {
        if let Kind::Int(int) = key.kind() {
            return self.get_int(int);
        }

        let key = normalized(key);

        if let Kind::Int(int) = key.kind() {
            return self.get_int(int);
        }

        match hash_key(&key) {
            Some(hash) => self.get_hashed(&key, hash),
            None => Value::Nil,
        }
    }

    #[inline(always)]
    pub(crate) fn find_hashed(&self, key: &Value, hash: u64) -> Option<&Value> {
        let value = &self.entries[self.slot(key, hash)?].1;
        (!value.is_nil()).then_some(value)
    }

    #[inline(always)]
    pub(crate) fn find_hinted(&self, key: &Value, hash: u64, hint: &Hint) -> Option<&Value> {
        let value = &self.entries[self.hinted_slot(key, hash, hint)?].1;
        (!value.is_nil()).then_some(value)
    }

    pub fn get_hashed(&self, key: &Value, hash: u64) -> Value {
        self.slot(key, hash)
            .map(|slot| self.entries[slot].1.clone())
            .unwrap_or_default()
    }

    #[inline(always)]
    fn hinted_slot(&self, key: &Value, hash: u64, hint: &Hint) -> Option<usize> {
        let guess = hint.get() as usize;

        if let Some((stored, _, _)) = self.entries.get(guess)
            && same_key(stored, key)
        {
            return Some(guess);
        }

        self.probe_and_hint(key, hash, hint)
    }

    #[cold]
    #[inline(never)]
    fn probe_and_hint(&self, key: &Value, hash: u64, hint: &Hint) -> Option<usize> {
        let slot = self.slot(key, hash)?;
        hint.set(slot as u32);
        Some(slot)
    }

    #[inline(always)]
    pub(crate) fn entry(&self, slot: usize) -> Option<&Entry> {
        self.entries.get(slot)
    }

    #[inline(always)]
    pub(crate) fn entry_mut(&mut self, slot: usize) -> Option<&mut Entry> {
        self.absent.set(0);
        self.entries.get_mut(slot)
    }

    #[inline(always)]
    pub fn get_hinted(&self, key: &Value, hash: u64, hint: &Hint) -> Value {
        self.hinted_slot(key, hash, hint)
            .map(|slot| self.entries[slot].1.clone())
            .unwrap_or_default()
    }

    #[inline(always)]
    pub fn set_existing_hinted(
        &mut self,
        key: &Value,
        hash: u64,
        hint: &Hint,
        value: Value,
    ) -> Result<(), Value> {
        self.absent.set(0);

        match self.hinted_slot(key, hash, hint) {
            Some(slot) if !self.entries[slot].1.is_nil() && !value.is_nil() => {
                self.entries[slot].1.store(value);
                Ok(())
            }
            _ => Err(value),
        }
    }

    #[inline(always)]
    pub(crate) fn lacks_flag(&self, flag: u8) -> bool {
        self.absent.get() & flag != 0
    }

    #[inline(never)]
    pub(crate) fn lacks_slowly(&self, flag: u8, key: &Value, hash: u64) -> bool {
        self.lacks(flag, key, hash)
    }

    #[inline(always)]
    pub(crate) fn lacks(&self, flag: u8, key: &Value, hash: u64) -> bool {
        if self.absent.get() & flag != 0 {
            return true;
        }

        let lacking = !self.has_hashed(key, hash);

        if lacking {
            self.absent.set(self.absent.get() | flag);
        }

        lacking
    }

    pub fn has_hashed(&self, key: &Value, hash: u64) -> bool {
        self.slot(key, hash)
            .is_some_and(|slot| !self.entries[slot].1.is_nil())
    }

    #[inline(always)]
    pub(crate) fn array_get(&self, index: i64) -> Option<ManuallyDrop<Value>> {
        self.array.peek(array_position(index))
    }

    #[inline(always)]
    pub(crate) fn array_present(&self, index: i64) -> Option<ManuallyDrop<Value>> {
        self.array.present(array_position(index))
    }

    #[inline(always)]
    pub(crate) fn array_store_scalar(&mut self, index: i64, value: &Value, plain: bool) -> bool {
        let position = array_position(index);

        if position < self.array.len() {
            if !plain && self.array.is_nil_at(position) {
                return false;
            }

            return self.array.store_scalar(position, value);
        }

        position == self.array.len()
            && plain
            && self.entries.is_empty()
            && self.array.push_scalar(value)
    }

    #[inline(always)]
    pub(crate) fn array_set(&mut self, index: i64, value: Value) -> Result<(), Value> {
        if value.is_nil() {
            return Err(value);
        }

        let position = array_position(index);

        if position < self.array.len() {
            drop(self.array.replace(position, value));
            return Ok(());
        }

        if position == self.array.len() && self.entries.is_empty() {
            self.push(value);
            return Ok(());
        }

        Err(value)
    }

    pub fn get_int(&self, index: i64) -> Value {
        if let Some(value) = self.array_get(index) {
            return (*value).clone();
        }

        self.get_hashed(&Value::Int(index), finish(index as u64))
    }

    pub fn get_str(&self, key: &str) -> Value {
        let hash = hash_bytes(key.as_bytes());

        let matches = |entry: &Entry| {
            entry.2 == hash
                && matches!(entry.0.kind(), Kind::Str(text) if text[..] == *key.as_bytes())
        };

        let slot = if self.entries.len() <= SMALL_TABLE {
            self.entries.iter().position(matches)
        } else {
            self.slots
                .find(hash, |&slot| matches(&self.entries[slot]))
                .copied()
        };

        slot.map(|slot| self.entries[slot].1.clone())
            .unwrap_or_default()
    }

    pub fn set(&mut self, key: Value, value: Value) -> Result<(), &'static str> {
        let key = normalized(&key);

        match key.kind() {
            Kind::Nil => return Err("index is nil"),
            Kind::Float(float) if float.is_nan() => return Err("index is NaN"),
            _ => {}
        }

        if let Kind::Int(int) = key.kind() {
            let length = self.array.len() as i64;

            if int >= 1 && int <= length {
                drop(self.array.replace(int as usize - 1, value));
                self.trim();
                return Ok(());
            }

            if int == length + 1 && !value.is_nil() {
                self.remove_entry(&key);
                self.push(value);
                self.absorb();
                return Ok(());
            }
        }

        let Some(hash) = hash_key(&key) else {
            return Ok(());
        };

        self.set_hashed(key, hash, value);
        Ok(())
    }

    /// Puts a value into the list and moves those from `position` on up. A list that isn't all in
    /// the array part is left alone, and the value handed back.
    pub(crate) fn insert_into_list(&mut self, position: usize, value: Value) -> Result<(), Value> {
        let length = self.array.len();

        if value.is_nil()
            || !(1..=length).contains(&position)
            || (self.array.is_full() && self.is_sparse())
        {
            return Err(value);
        }

        let _ = self.set(Value::Int(length as i64 + 1), value);
        self.array.last_to_front(position - 1, length + 1);
        Ok(())
    }

    /// Takes a value out of the list and moves those behind it down, if the list is all in the
    /// array part.
    pub(crate) fn remove_from_list(&mut self, position: usize) -> Option<Value> {
        let length = self.array.len();

        if !(1..=length).contains(&position) {
            return None;
        }

        self.array.first_to_back(position - 1, length);
        let removed = self.array.replace(length - 1, Value::Nil);
        self.trim();
        Some(removed)
    }

    /// Adds to the end of the list. A list that was used up from the front, as a queue is, first
    /// moves in with the other keys, which take no room for the places in front.
    #[inline(always)]
    fn push(&mut self, value: Value) {
        if self.array.is_full() && self.array.len() >= KEPT_CAPACITY && self.is_sparse() {
            self.leave_array();
            let index = self.border.get() + 1;
            self.border.set(index);
            self.set_hashed(Value::Int(index), finish(index as u64), value);
            return;
        }

        self.array.push(value);
    }

    #[cold]
    fn is_sparse(&self) -> bool {
        let used = self.array.iter().filter(|value| !value.is_nil()).count();

        used * SPARSE <= self.array.len()
    }

    #[cold]
    fn leave_array(&mut self) {
        self.trimmed = self.trimmed.max(self.array.len());
        self.border.set(self.array.len() as i64);

        for (index, value) in (1..).zip(self.array.take()) {
            self.set_hashed(Value::Int(index), finish(index as u64), value);
        }
    }

    pub fn set_hashed(&mut self, key: Value, hash: u64, value: Value) {
        self.absent.set(0);

        match self.slot(&key, hash) {
            Some(slot) => {
                if value.is_nil() && !self.entries[slot].1.is_nil() {
                    self.holes += 1;
                } else if !value.is_nil() && self.entries[slot].1.is_nil() {
                    self.holes -= 1;
                }

                self.entries[slot].1 = value;
                self.release_dead();
            }
            None if value.is_nil() => {}
            None => {
                if self.holes > 16 && self.holes * 2 > self.entries.len() {
                    self.compact();
                    self.shrink_entries();
                }

                self.emptied = false;

                let slot = self.entries.len();
                self.make_room();
                self.entries.push((key, value, hash));

                if slot == SMALL_TABLE {
                    self.index_slots();
                } else if slot > SMALL_TABLE {
                    let entries = &self.entries;
                    self.slots
                        .insert_unique(hash, slot, |&existing| entries[existing].2);
                }
            }
        }
    }

    pub fn set_str(&mut self, key: &str, value: Value) {
        self.absent.set(0);
        let _ = self.set(Value::str(key), value);
    }

    /// Passes on every name with its value. A name may be swapped for another copy of itself.
    pub(crate) fn each_name(&mut self, each: &mut impl FnMut(&mut Value, &Value)) {
        for (key, value, _) in &mut self.entries {
            if key.is_str() {
                each(key, value);
            }
        }
    }

    fn remove_entry(&mut self, key: &Value) {
        self.absent.set(0);

        let Some(hash) = hash_key(key) else {
            return;
        };

        if let Some(slot) = self.slot(key, hash) {
            self.move_out(slot);
        }
    }

    /// Stores the values of a list as written, from the place after `last` on. Gaps stay in the
    /// list, empty places at its end do not.
    pub(crate) fn set_list(&mut self, last: usize, values: impl Iterator<Item = Value>) {
        self.absent.set(0);
        self.array.pad(last);

        for (position, value) in (last..).zip(values) {
            if position < self.array.len() {
                drop(self.array.replace(position, value));
                continue;
            }

            if !self.entries.is_empty() {
                self.remove_entry(&Value::Int(position as i64 + 1));
            }

            self.array.push(value);
        }

        self.trim();

        if !self.entries.is_empty() {
            self.absorb();
        }
    }

    /// Another table with the same keys and values, without the metatable.
    pub(crate) fn duplicate(&self) -> Table {
        let mut copy = Table::with_capacity(self.array.len(), self.entries.len() - self.holes);
        copy.set_list(0, self.array.iter().map(|value| (*value).clone()));

        for (key, value, hash) in &self.entries {
            copy.set_hashed(key.clone(), *hash, value.clone());
        }

        copy.border.set(self.border.get());

        copy
    }

    /// Takes the value and forgets the key too, so `next` never takes the slot for the key's place.
    fn move_out(&mut self, slot: usize) -> Value {
        let entry = &mut self.entries[slot];
        let value = std::mem::take(&mut entry.1);
        entry.0 = Value::Nil;
        self.holes += usize::from(!value.is_nil());
        value
    }

    fn trim(&mut self) {
        self.trimmed = self.trimmed.max(self.array.len());

        while self.array.last_is_nil() {
            self.array.pop();
        }

        self.array.shrink();
    }

    /// Forgets the removed keys once no other is left. Until then a loop over the table may still
    /// stand at one of them.
    #[inline(always)]
    fn release_dead(&mut self) {
        if self.holes == self.entries.len() && self.holes > 0 {
            self.release_all();
        }
    }

    #[cold]
    fn release_all(&mut self) {
        self.emptied = true;
        self.holes = 0;
        self.border.set(0);
        release_entries(&mut self.entries);
        self.slots.clear();
        self.shrink_entries();
    }

    fn shrink_entries(&mut self) {
        let capacity = self.entries.capacity();

        if capacity <= KEPT_CAPACITY || self.entries.len() > capacity / 4 {
            return;
        }

        let before = self.entry_bytes();
        self.entries.shrink_to(self.entries.len() * 2);
        crate::memory::resized(before, self.entry_bytes());

        let entries = &self.entries;
        self.slots
            .shrink_to(entries.len() * 2, |&slot| entries[slot].2);
    }

    fn absorb(&mut self) {
        self.absent.set(0);

        loop {
            let next = self.array.len() as i64 + 1;

            let Some(slot) = self
                .slot(&Value::Int(next), finish(next as u64))
                .filter(|slot| !self.entries[*slot].1.is_nil())
            else {
                break;
            };

            let value = self.move_out(slot);
            self.array.push(value);
        }

        self.release_dead();
    }

    fn compact(&mut self) {
        self.absent.set(0);
        self.entries.retain(|entry| !entry.1.is_nil());

        self.index_slots();
        self.holes = 0;
    }

    pub(crate) fn visit_slots(&self, mut visit: impl FnMut(&Value, &Value)) {
        for (index, value) in self.array.iter().enumerate() {
            visit(&Value::Int(index as i64 + 1), &value);
        }

        for (key, value, _) in &self.entries {
            visit(key, value);
        }
    }

    pub fn length(&self) -> i64 {
        if !self.array.is_empty() {
            return self.array.len() as i64;
        }

        let mut border = self.border.get();

        while border > 0 && self.get_int(border).is_nil() {
            border -= 1;
        }

        while !self.get_int(border + 1).is_nil() {
            border += 1;
        }

        self.border.set(border);
        border
    }

    pub fn array_len(&self) -> usize {
        self.array.len()
    }

    pub fn next(&self, key: &Value) -> Result<Option<(Value, Value)>, &'static str> {
        let key = normalized(key);
        let mut start_array = 0;
        let mut start_entries = 0;

        match key.kind() {
            Kind::Nil => {}
            Kind::Int(int) if int >= 1 && (int as u64) <= self.array.len() as u64 => {
                start_array = int as usize;
            }
            _ => {
                let slot = hash_key(&key).and_then(|hash| self.slot(&key, hash));
                let was_in_array = key
                    .int()
                    .is_some_and(|int| int >= 1 && int as u64 <= self.trimmed as u64);
                start_array = self.array.len();

                start_entries = match slot {
                    Some(slot) => slot + 1,
                    None if was_in_array || self.emptied => 0,
                    None => return Err("invalid key to 'next'"),
                };
            }
        }

        for position in start_array..self.array.len() {
            if let Some(value) = self.array.present(position) {
                return Ok(Some((Value::Int(position as i64 + 1), (*value).clone())));
            }
        }

        Ok(self.entries[start_entries.min(self.entries.len())..]
            .iter()
            .find(|(_, value, _)| !value.is_nil())
            .map(|(key, value, _)| (key.clone(), value.clone())))
    }

    pub fn values(&self) -> impl Iterator<Item = Value> + '_ {
        self.array
            .iter()
            .map(|value| (*value).clone())
            .chain(self.entries.iter().map(|(_, value, _)| value.clone()))
            .filter(|value| !value.is_nil())
    }
}
