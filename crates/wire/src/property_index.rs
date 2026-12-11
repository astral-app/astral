use core::cell::RefCell;

use super::cursor::Cursor;
use super::format::{Span, property_cursor};
use super::tag::Tag;

const REMEMBERED_BUFFERS: usize = 4;

type StringSlot = (u16, u32, u32);

#[derive(Default)]
struct Buffer {
    bytes: usize,
    length: usize,
    spans: super::fast_map::HashMap<usize, (u32, u32)>,
    slots: Vec<StringSlot>,
}

thread_local! {
    static BUFFERS: RefCell<Vec<Buffer>> = const { RefCell::new(Vec::new()) };
}

pub fn scanned(bytes: &[u8]) {
    BUFFERS.with(|buffers| {
        let mut buffers = buffers.borrow_mut();
        let key = bytes.as_ptr() as usize;

        let mut buffer = match buffers.iter().position(|buffer| buffer.bytes == key) {
            Some(position) => buffers.remove(position),
            None if buffers.len() == REMEMBERED_BUFFERS => buffers.remove(0),
            None => Buffer::default(),
        };

        buffer.bytes = key;
        buffer.length = bytes.len();
        buffer.spans.clear();
        buffer.slots.clear();
        buffers.push(buffer);
    });
}

fn index_span(bytes: &[u8], span: &Span, slots: &mut Vec<StringSlot>) -> (u32, u32) {
    let first = slots.len();
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if tag != Tag::String {
            cursor.skip_value(tag, 0);
            continue;
        }

        let length = cursor.read32();
        let offset = cursor.offset();

        if cursor.take(length as usize).is_none() {
            break;
        }

        slots.push((property, offset as u32, length));
    }

    (first as u32, (slots.len() - first) as u32)
}

fn indexed(bytes: &[u8], span: &Span, wanted: u16) -> Option<Option<(usize, usize)>> {
    BUFFERS.with(|buffers| {
        let mut buffers = buffers.borrow_mut();
        let key = bytes.as_ptr() as usize;
        let buffer = buffers
            .iter_mut()
            .find(|buffer| buffer.bytes == key && bytes.len() <= buffer.length)?;
        let Buffer { spans, slots, .. } = buffer;
        let (first, count) = *spans
            .entry(span.start)
            .or_insert_with(|| index_span(bytes, span, slots));
        let found = slots[first as usize..(first + count) as usize]
            .iter()
            .find(|(property, _, _)| *property == wanted)
            .map(|(_, offset, length)| (*offset as usize, *length as usize))
            .filter(|(offset, length)| offset + length <= bytes.len());

        Some(found)
    })
}

fn scan_for<'a>(bytes: &'a [u8], span: &Span, wanted: u16) -> Option<&'a [u8]> {
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && tag == Tag::String {
            let length = cursor.read32() as usize;
            return cursor.take(length);
        }

        cursor.skip_value(tag, 0);
    }

    None
}

pub fn find_string<'a>(bytes: &'a [u8], span: &Span, wanted: u16) -> Option<&'a [u8]> {
    match indexed(bytes, span, wanted) {
        Some(found) => {
            let (offset, length) = found?;
            Cursor::new(bytes, offset).take(length)
        }
        None => scan_for(bytes, span, wanted),
    }
}
