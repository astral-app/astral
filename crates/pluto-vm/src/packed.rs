use std::mem::ManuallyDrop;

use crate::value::Value;

#[derive(Default)]
pub(crate) struct PackedArray {
    values: Vec<Value>,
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
        PackedArray {
            values: Vec::with_capacity(capacity),
        }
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

    pub(crate) fn push(&mut self, value: Value) {
        if self.values.len() == self.values.capacity() {
            self.values.reserve((self.values.capacity()).max(4));
        }
        self.values.push(value);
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
