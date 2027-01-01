use super::tag::{Op, Tag};
use core::ffi::{CStr, c_char};

pub use astral_base::out::*;

/// What a batch for Discord needs beyond its bytes: the property names this Discord has.
pub trait PropertyOut {
    fn finish(self, buffer: &mut AstralWireBuffer) -> bool;
    fn to_vec(&self) -> Vec<u8>;
    fn prop_gradient(&mut self, id: u16, angle: f64, colors: &[u32]);
}

fn without_absent(out: &Out) -> Option<Out> {
    super::properties::any_absent()
        .then(|| super::absent::without_absent(out.written()))
        .flatten()
}

impl PropertyOut for Out {
    fn finish(mut self, buffer: &mut AstralWireBuffer) -> bool {
        if self.failed == 0
            && let Some(present) = without_absent(&self)
        {
            core::mem::replace(&mut self, present).discard();
        }

        self.hand_over(buffer)
    }

    fn to_vec(&self) -> Vec<u8> {
        if self.bytes.is_null() || self.failed != 0 {
            return Vec::new();
        }

        if let Some(present) = without_absent(self) {
            let bytes = present.written().to_vec();
            present.discard();
            return bytes;
        }

        self.written().to_vec()
    }

    fn prop_gradient(&mut self, id: u16, angle: f64, colors: &[u32]) {
        let properties = super::properties::current();
        self.put16(id);
        self.put_tag(Tag::Map);
        self.put32(3);
        self.prop_number(properties.angle, angle);
        self.put16(properties.colors);
        self.put_tag(Tag::Array);
        self.put32(colors.len() as u32);

        for color in colors {
            self.put_tag(Tag::Long);
            self.put(&i64::from(*color).to_le_bytes());
        }

        self.put16(properties.positions);
        self.put_tag(Tag::Array);
        self.put32(colors.len() as u32);

        for index in 0..colors.len() {
            self.put_tag(Tag::Double);

            let position = if colors.len() > 1 {
                index as f64 / (colors.len() - 1) as f64
            } else {
                0.0
            };

            self.put(&position.to_le_bytes());
        }
    }
}

fn out<'a>(pointer: *mut Out) -> Option<&'a mut Out> {
    unsafe { pointer.as_mut() }
}

fn c_bytes<'a>(text: *const c_char) -> &'a [u8] {
    if text.is_null() {
        return &[];
    }

    unsafe { CStr::from_ptr(text) }.to_bytes()
}

pub unsafe fn wire_put8(pointer: *mut Out, value: u8) {
    if let Some(out) = out(pointer) {
        out.put8(value);
    }
}

fn property(out: &mut Out, property: u16, tag: Tag) {
    out.put16(property);
    out.put_tag(tag);
}

pub unsafe fn wire_prop_string(pointer: *mut Out, id: u16, value: *const c_char) {
    let Some(out) = out(pointer) else { return };
    property(out, id, Tag::String);
    out.put_string(c_bytes(value));
}

pub unsafe fn wire_prop_int(pointer: *mut Out, id: u16, value: i32) {
    let Some(out) = out(pointer) else { return };
    property(out, id, Tag::Int);
    out.put(&value.to_le_bytes());
}

pub unsafe fn wire_put_children(pointer: *mut Out, parent: i32, children: *const i32, count: u32) {
    let Some(out) = out(pointer) else { return };

    if count == 0 {
        out.put_children(parent, &[]);
        return;
    }

    if children.is_null() {
        out.put_op(Op::SetChildren);
        out.put(&parent.to_le_bytes());
        out.put32(count);
        out.failed = 1;
        return;
    }

    out.put_children(parent, unsafe {
        core::slice::from_raw_parts(children, count as usize)
    });
}

pub unsafe fn wire_prop_gradient(
    pointer: *mut Out,
    id: u16,
    angle: f64,
    colors: *const u32,
    count: u32,
) {
    let Some(out) = out(pointer) else { return };

    let colors = if colors.is_null() || count == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(colors, count as usize) }
    };

    out.prop_gradient(id, angle, colors);
}
