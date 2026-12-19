use std::ops::{Deref, DerefMut, Index, IndexMut, Range, RangeFrom, RangeInclusive, RangeTo};

use crate::value::Value;

#[derive(Default)]
pub struct Stack(pub Vec<Value>);

impl Deref for Stack {
    type Target = Vec<Value>;

    fn deref(&self) -> &Vec<Value> {
        &self.0
    }
}

impl DerefMut for Stack {
    fn deref_mut(&mut self) -> &mut Vec<Value> {
        &mut self.0
    }
}

impl Index<usize> for Stack {
    type Output = Value;

    #[inline(always)]
    fn index(&self, slot: usize) -> &Value {
        debug_assert!(slot < self.0.len());
        unsafe { self.0.get_unchecked(slot) }
    }
}

impl IndexMut<usize> for Stack {
    #[inline(always)]
    fn index_mut(&mut self, slot: usize) -> &mut Value {
        debug_assert!(slot < self.0.len());
        unsafe { self.0.get_unchecked_mut(slot) }
    }
}

macro_rules! checked_ranges {
    ($($range:ty),*) => {$(
        impl Index<$range> for Stack {
            type Output = [Value];

            fn index(&self, range: $range) -> &[Value] {
                &self.0[range]
            }
        }

        impl IndexMut<$range> for Stack {
            fn index_mut(&mut self, range: $range) -> &mut [Value] {
                &mut self.0[range]
            }
        }
    )*};
}

checked_ranges!(
    Range<usize>,
    RangeFrom<usize>,
    RangeInclusive<usize>,
    RangeTo<usize>
);
