use std::mem::ManuallyDrop;

use crate::value::Value;

/// Lists that never grew past this keep their memory.
pub(crate) const KEPT_CAPACITY: usize = 64;

#[derive(Default)]
pub(crate) struct PackedArray {
    values: Vec<Value>,
}

impl Drop for PackedArray {
    #[inline(always)]
    fn drop(&mut self) {
        crate::memory::shrank(self.bytes());
    }
}

#[inline(always)]
fn borrowed(value: &Value) -> ManuallyDrop<Value> {
    ManuallyDrop::new(unsafe { Value::from_bits(value.bits()) })
}

impl PackedArray {
    #[cfg_attr(
        not(all(
            target_arch = "aarch64",
            any(target_os = "macos", target_os = "linux", target_os = "android")
        )),
        allow(dead_code)
    )]
    pub(crate) const VALUES_OFFSET: usize = std::mem::offset_of!(PackedArray, values);

    pub(crate) fn with_capacity(capacity: usize) -> Self {
        let values = Vec::with_capacity(capacity);
        crate::memory::grew(capacity * size_of::<Value>());
        PackedArray { values }
    }

    #[inline(always)]
    pub(crate) fn bytes(&self) -> usize {
        self.values.capacity() * size_of::<Value>()
    }

    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.values.len()
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    #[inline(always)]
    pub(crate) fn present(&self, position: usize) -> Option<ManuallyDrop<Value>> {
        let value = self.values.get(position)?;
        (!value.is_nil()).then(|| borrowed(value))
    }

    #[inline(always)]
    pub(crate) fn is_nil_at(&self, position: usize) -> bool {
        self.values.get(position).is_none_or(Value::is_nil)
    }

    #[inline(always)]
    pub(crate) fn peek(&self, position: usize) -> Option<ManuallyDrop<Value>> {
        self.values.get(position).map(borrowed)
    }

    #[inline(always)]
    pub(crate) fn store_scalar(&mut self, position: usize, value: &Value) -> bool {
        self.values
            .get_mut(position)
            .is_some_and(|target| value.copy_scalar_into(target))
    }

    #[inline(always)]
    pub(crate) fn push_scalar(&mut self, value: &Value) -> bool {
        if !value.is_scalar() || self.values.len() == self.values.capacity() {
            return false;
        }

        self.values.push(unsafe { Value::from_bits(value.bits()) });
        true
    }

    pub(crate) fn replace(&mut self, position: usize, value: Value) -> Value {
        std::mem::replace(&mut self.values[position], value)
    }

    /// Moves the last of the values from `start` up to `end` in front of the others.
    pub(crate) fn last_to_front(&mut self, start: usize, end: usize) {
        self.values[start..end].rotate_right(1);
    }

    /// Moves the first of the values from `start` up to `end` behind the others.
    pub(crate) fn first_to_back(&mut self, start: usize, end: usize) {
        self.values[start..end].rotate_left(1);
    }

    #[cold]
    fn grow(&mut self) {
        let before = self.values.capacity();
        self.values.reserve(before.max(4));
        crate::memory::resized(
            before * size_of::<Value>(),
            self.values.capacity() * size_of::<Value>(),
        );
    }

    pub(crate) fn push(&mut self, value: Value) {
        if self.values.len() == self.values.capacity() {
            self.grow();
        }

        self.values.push(value);
    }

    pub(crate) fn is_full(&self) -> bool {
        self.values.len() == self.values.capacity()
    }

    /// Gives memory back once most of it is unused, keeping some room to grow again.
    pub(crate) fn shrink(&mut self) {
        let capacity = self.values.capacity();

        if capacity <= KEPT_CAPACITY || self.values.len() > capacity / 4 {
            return;
        }

        let before = self.bytes();
        self.values.shrink_to(self.values.len() * 2);
        crate::memory::resized(before, self.bytes());
    }

    /// Empties the list, leaving no memory behind.
    pub(crate) fn take(&mut self) -> Vec<Value> {
        crate::memory::shrank(self.bytes());
        std::mem::take(&mut self.values)
    }

    pub(crate) fn pad(&mut self, length: usize) {
        while self.values.len() < length {
            self.push(Value::Nil);
        }
    }

    pub(crate) fn pop(&mut self) -> Option<Value> {
        self.values.pop()
    }

    pub(crate) fn last_is_nil(&self) -> bool {
        self.values.last().is_some_and(Value::is_nil)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = ManuallyDrop<Value>> + '_ {
        self.values.iter().map(borrowed)
    }
}
