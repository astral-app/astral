use std::alloc::Layout;
use std::mem::{ManuallyDrop, MaybeUninit};
use std::ptr::NonNull;

use crate::value::Value;

const PAYLOAD: usize = std::mem::align_of::<Value>();
const NIL: u8 = 0;
const SLOT: usize = std::mem::size_of::<u64>() + 1;

pub(crate) struct PackedArray {
    base: NonNull<u8>,
    len: usize,
    capacity: usize,
}

impl Default for PackedArray {
    fn default() -> Self {
        PackedArray {
            base: NonNull::dangling(),
            len: 0,
            capacity: 0,
        }
    }
}

#[inline(always)]
fn split(value: &Value) -> (u8, MaybeUninit<u64>) {
    let start = value as *const Value as *const u8;
    unsafe {
        (
            *start,
            std::ptr::read(start.add(PAYLOAD) as *const MaybeUninit<u64>),
        )
    }
}

#[inline(always)]
pub(crate) unsafe fn assemble(tag: u8, payload: MaybeUninit<u64>) -> ManuallyDrop<Value> {
    let mut value = MaybeUninit::<Value>::uninit();
    let start = value.as_mut_ptr() as *mut u8;
    unsafe {
        *start = tag;
        std::ptr::write(start.add(PAYLOAD) as *mut MaybeUninit<u64>, payload);
        ManuallyDrop::new(value.assume_init())
    }
}

#[inline(always)]
pub(crate) unsafe fn write_scalar(target: *mut Value, tag: u8, payload: MaybeUninit<u64>) {
    let start = target as *mut u8;
    unsafe {
        *start = tag;
        std::ptr::write(start.add(PAYLOAD) as *mut MaybeUninit<u64>, payload);
    }
}

#[inline(always)]
pub(crate) fn is_scalar_tag(tag: u8) -> bool {
    !(4..10).contains(&tag)
}

fn layout(capacity: usize) -> Layout {
    Layout::from_size_align(capacity * SLOT, std::mem::align_of::<u64>())
        .expect("array capacity fits in memory")
}

impl PackedArray {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        let mut array = PackedArray::default();
        if capacity > 0 {
            array.reallocate(capacity);
        }
        array
    }

    fn reallocate(&mut self, capacity: usize) {
        let block = unsafe { std::alloc::alloc(layout(capacity)) };
        let Some(block) = NonNull::new(block) else {
            std::alloc::handle_alloc_error(layout(capacity));
        };
        let base = unsafe { block.add(capacity * std::mem::size_of::<u64>()) };
        if self.capacity > 0 {
            let payload_bytes = self.len * std::mem::size_of::<u64>();
            unsafe {
                std::ptr::copy_nonoverlapping(
                    self.base.as_ptr().sub(payload_bytes),
                    base.as_ptr().sub(payload_bytes),
                    payload_bytes,
                );
                std::ptr::copy_nonoverlapping(self.base.as_ptr(), base.as_ptr(), self.len);
                std::alloc::dealloc(self.block(), layout(self.capacity));
            }
        }
        self.base = base;
        self.capacity = capacity;
    }

    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn block(&self) -> *mut u8 {
        unsafe {
            self.base
                .as_ptr()
                .sub(self.capacity * std::mem::size_of::<u64>())
        }
    }

    #[inline(always)]
    fn tag(&self, position: usize) -> u8 {
        unsafe { *self.base.as_ptr().add(position) }
    }

    #[inline(always)]
    fn payload_slot(&self, position: usize) -> *mut MaybeUninit<u64> {
        unsafe { (self.base.as_ptr() as *mut MaybeUninit<u64>).sub(position + 1) }
    }

    #[inline(always)]
    fn payload(&self, position: usize) -> MaybeUninit<u64> {
        unsafe { *self.payload_slot(position) }
    }

    #[inline(always)]
    fn write(&mut self, position: usize, tag: u8, payload: MaybeUninit<u64>) {
        unsafe {
            *self.base.as_ptr().add(position) = tag;
            *self.payload_slot(position) = payload;
        }
    }

    #[inline(always)]
    pub(crate) fn present(&self, position: usize) -> Option<(u8, MaybeUninit<u64>)> {
        if position >= self.len {
            return None;
        }
        let tag = self.tag(position);
        if tag == NIL {
            return None;
        }
        Some((tag, self.payload(position)))
    }

    #[inline(always)]
    pub(crate) fn is_nil_at(&self, position: usize) -> bool {
        position >= self.len || self.tag(position) == NIL
    }

    #[inline(always)]
    pub(crate) fn peek(&self, position: usize) -> Option<ManuallyDrop<Value>> {
        if position >= self.len {
            return None;
        }
        Some(unsafe { assemble(self.tag(position), self.payload(position)) })
    }

    #[inline(always)]
    pub(crate) fn store_scalar(&mut self, position: usize, value: &Value) -> bool {
        let (tag, payload) = split(value);
        if position >= self.len || !is_scalar_tag(tag) || !is_scalar_tag(self.tag(position)) {
            return false;
        }
        self.write(position, tag, payload);
        true
    }

    #[inline(always)]
    pub(crate) fn push_scalar(&mut self, value: &Value) -> bool {
        let (tag, payload) = split(value);
        if !is_scalar_tag(tag) || self.len == self.capacity {
            return false;
        }
        self.write(self.len, tag, payload);
        self.len += 1;
        true
    }

    pub(crate) fn replace(&mut self, position: usize, value: Value) -> Value {
        assert!(position < self.len, "array position in bounds");
        let value = ManuallyDrop::new(value);
        let (tag, payload) = split(&value);
        let old = unsafe { assemble(self.tag(position), self.payload(position)) };
        self.write(position, tag, payload);
        ManuallyDrop::into_inner(old)
    }

    pub(crate) fn push(&mut self, value: Value) {
        if self.len == self.capacity {
            self.reallocate((self.capacity * 2).max(4));
        }
        let value = ManuallyDrop::new(value);
        let (tag, payload) = split(&value);
        self.write(self.len, tag, payload);
        self.len += 1;
    }

    pub(crate) fn pop(&mut self) -> Option<Value> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(ManuallyDrop::into_inner(unsafe {
            assemble(self.tag(self.len), self.payload(self.len))
        }))
    }

    pub(crate) fn last_is_nil(&self) -> bool {
        self.len > 0 && self.tag(self.len - 1) == NIL
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = ManuallyDrop<Value>> + '_ {
        (0..self.len)
            .map(|position| unsafe { assemble(self.tag(position), self.payload(position)) })
    }
}

impl Drop for PackedArray {
    fn drop(&mut self) {
        if self.capacity == 0 {
            return;
        }
        for position in 0..self.len {
            let tag = self.tag(position);
            if !is_scalar_tag(tag) {
                drop(ManuallyDrop::into_inner(unsafe {
                    assemble(tag, self.payload(position))
                }));
            }
        }
        unsafe { std::alloc::dealloc(self.block(), layout(self.capacity)) };
    }
}
