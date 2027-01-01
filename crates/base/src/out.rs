use super::tag::{Op, Tag};
use core::ffi::{c_int, c_void};
use core::sync::atomic::{AtomicUsize, Ordering};

unsafe extern "C" {
    fn realloc(pointer: *mut c_void, size: usize) -> *mut c_void;
    fn free(pointer: *mut c_void);
}

const INITIAL_CAPACITY: usize = 4096;
const MAX_CAPACITY_HINT: usize = 4 << 20;

static BATCH_CAPACITY: AtomicUsize = AtomicUsize::new(INITIAL_CAPACITY);

#[repr(C)]
pub struct Out {
    pub bytes: *mut u8,
    pub length: usize,
    pub capacity: usize,
    pub failed: c_int,
}

#[repr(C)]
pub struct AstralWireBuffer {
    pub bytes: *mut u8,
    pub length: usize,
}

pub const WIRE_VERSION: u8 = 1;

impl Default for Out {
    fn default() -> Self {
        Out {
            bytes: core::ptr::null_mut(),
            length: 0,
            capacity: 0,
            failed: 0,
        }
    }
}

impl Out {
    /// Continues a buffer that was made with malloc, which this takes over.
    pub fn adopt(bytes: *mut u8, length: usize) -> Self {
        Out {
            bytes,
            length,
            capacity: length,
            failed: 0,
        }
    }

    pub fn written(&self) -> &[u8] {
        if self.bytes.is_null() {
            return &[];
        }

        unsafe { core::slice::from_raw_parts(self.bytes, self.length) }
    }

    pub fn written_mut(&mut self) -> &mut [u8] {
        if self.bytes.is_null() {
            return &mut [];
        }

        unsafe { core::slice::from_raw_parts_mut(self.bytes, self.length) }
    }

    pub fn batch() -> Self {
        let mut out = Out::default();
        out.reserve(BATCH_CAPACITY.load(Ordering::Relaxed));
        out.put8(WIRE_VERSION);

        out
    }

    pub fn hand_over(self, buffer: &mut AstralWireBuffer) -> bool {
        if self.failed != 0 {
            self.discard();
            return false;
        }

        BATCH_CAPACITY.store(
            self.length.clamp(INITIAL_CAPACITY, MAX_CAPACITY_HINT),
            Ordering::Relaxed,
        );
        buffer.bytes = self.bytes;
        buffer.length = self.length;

        true
    }

    pub fn discard(self) {
        unsafe { free(self.bytes.cast()) };
    }

    pub fn prop_count(&mut self, count: u16) {
        self.put16(count);
    }

    pub fn prop_number(&mut self, id: u16, value: f64) {
        self.put16(id);
        self.put_tag(Tag::Double);
        self.put(&value.to_le_bytes());
    }

    pub fn prop_int(&mut self, id: u16, value: i32) {
        self.put16(id);
        self.put_tag(Tag::Int);
        self.put(&value.to_le_bytes());
    }

    pub fn prop_string(&mut self, id: u16, value: &[u8]) {
        self.put16(id);
        self.put_tag(Tag::String);
        self.put_string(value);
    }

    pub fn prop_quad(&mut self, id: u16, quad: [f32; 4]) {
        self.put16(id);
        self.put_tag(Tag::Quad);

        for value in quad {
            self.put(&value.to_le_bytes());
        }
    }

    pub fn prop_words(&mut self, id: u16, words: &[u32]) {
        self.put16(id);
        self.put_tag(Tag::Words);
        self.put32(u32::try_from(words.len()).unwrap_or_default());

        for word in words {
            self.put32(*word);
        }
    }

    pub fn prop_long(&mut self, id: u16, value: i64) {
        self.put16(id);
        self.put_tag(Tag::Long);
        self.put(&value.to_le_bytes());
    }

    pub fn prop_bool(&mut self, id: u16, value: bool) {
        self.put16(id);
        self.put8(if value { 2 } else { 1 });
    }

    pub fn prop_unset(&mut self, id: u16) {
        self.put16(id);
        self.put_tag(Tag::Null);
    }

    pub fn prop_events(&mut self, id: u16, event: &[u8]) {
        self.put16(id);
        self.put_tag(Tag::Array);
        self.put32(1);
        self.put_tag(Tag::String);
        self.put_string(event);
    }

    pub fn put_children(&mut self, parent: i32, children: &[i32]) {
        let mut seen =
            super::fast_map::HashSet::with_capacity_and_hasher(children.len(), Default::default());
        let unique: Vec<i32> = children
            .iter()
            .copied()
            .filter(|child| seen.insert(*child))
            .collect();
        self.put_op(Op::SetChildren);
        self.put(&parent.to_le_bytes());
        self.put32(unique.len() as u32);

        for child in unique {
            self.put(&child.to_le_bytes());
        }
    }

    pub fn remove(&mut self, nodes: &[i32]) {
        self.put_op(Op::Remove);
        self.put32(nodes.len() as u32);

        for node in nodes {
            self.put(&node.to_le_bytes());
        }
    }

    pub fn create(&mut self, node: i32, kind: &[u8], count: u16) {
        self.put_op(Op::Create);
        self.put(&node.to_le_bytes());
        self.put16(kind.len() as u16);
        self.put(kind);
        self.prop_count(count);
    }

    pub fn update(&mut self, node: i32, count: u16) {
        self.put_op(Op::Update);
        self.put(&node.to_le_bytes());
        self.prop_count(count);
    }

    fn reserve(&mut self, more: usize) -> bool {
        if self.failed != 0 {
            return false;
        }

        let Some(needed) = self.length.checked_add(more) else {
            self.failed = 1;
            return false;
        };

        if needed <= self.capacity {
            return true;
        }

        let mut capacity = if self.capacity == 0 {
            INITIAL_CAPACITY
        } else {
            self.capacity
        };

        while capacity < needed {
            let Some(doubled) = capacity.checked_mul(2) else {
                self.failed = 1;
                return false;
            };

            capacity = doubled;
        }

        let grown = unsafe { realloc(self.bytes.cast(), capacity) };

        if grown.is_null() {
            self.failed = 1;
            return false;
        }

        self.bytes = grown.cast();
        self.capacity = capacity;

        true
    }

    pub fn put(&mut self, data: &[u8]) {
        if !self.reserve(data.len()) {
            return;
        }

        unsafe {
            core::ptr::copy_nonoverlapping(data.as_ptr(), self.bytes.add(self.length), data.len())
        };

        self.length += data.len();
    }

    pub fn put8(&mut self, value: u8) {
        self.put(&[value]);
    }

    pub fn put_tag(&mut self, tag: Tag) {
        self.put8(tag as u8);
    }

    pub fn put_op(&mut self, op: Op) {
        self.put8(op as u8);
    }

    pub fn put16(&mut self, value: u16) {
        self.put(&value.to_le_bytes());
    }

    pub fn patch16(&mut self, offset: usize, value: u16) {
        self.patch(offset, &value.to_le_bytes());
    }

    pub fn patch(&mut self, offset: usize, data: &[u8]) {
        if self.failed != 0 {
            return;
        }

        if let Some(target) = self.written_mut().get_mut(offset..offset + data.len()) {
            target.copy_from_slice(data);
        }
    }

    pub fn put32(&mut self, value: u32) {
        self.put(&value.to_le_bytes());
    }

    pub fn put_string(&mut self, text: &[u8]) {
        self.put32(text.len() as u32);
        self.put(text);
    }
}
