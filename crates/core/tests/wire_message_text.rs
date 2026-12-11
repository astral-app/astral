use core::ffi::{c_char, c_int};
use std::sync::atomic::{AtomicU32, Ordering};

use astral_core::wire::children::wire_expand_child_edits;
use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};

use astral_core::wire::message_text::{
    astral_wire_invalidate_transforms, astral_wire_refresh_message_texts,
    astral_wire_set_message_text_provider, astral_wire_set_span_transformer, wire_message_texts,
};

use astral_core::wire::out::{AstralWireBuffer, Out};
use astral_core::wire::properties::current;
use astral_core::wire::rewrite::astral_wire_buffer_free;

const OVERRIDDEN: u64 = 100_000_000_000_000_021;
const REUSED_BY: u64 = 100_000_000_000_000_022;
const RECYCLED_TO: u64 = 100_000_000_000_000_023;
const TRANSFORMED: u64 = 100_000_000_000_000_024;
const TEXT_NODE: i32 = 11;
const TRANSFORMED_NODE: i32 = 31;

static REVISION: AtomicU32 = AtomicU32::new(0);
static TRANSFORM_CALLS: AtomicU32 = AtomicU32::new(0);
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

unsafe extern "C" {
    fn malloc(size: usize) -> *mut core::ffi::c_void;
}

unsafe extern "C" fn mark_spans(
    message: u64,
    spans: *const u8,
    length: usize,
    transformed: *mut *mut u8,
    transformed_length: *mut usize,
) -> c_int {
    if message != TRANSFORMED {
        return 0;
    }

    TRANSFORM_CALLS.fetch_add(1, Ordering::SeqCst);
    let mut marked = unsafe { core::slice::from_raw_parts(spans, length) }.to_vec();
    marked.extend_from_slice(b"MARKED");

    unsafe {
        let buffer = malloc(marked.len()).cast::<u8>();
        core::ptr::copy_nonoverlapping(marked.as_ptr(), buffer, marked.len());
        *transformed = buffer;
        *transformed_length = marked.len();
    }

    1
}

unsafe extern "C" fn provide(
    message: u64,
    text: *mut c_char,
    capacity: usize,
    _: *mut c_char,
    _: usize,
) -> c_int {
    if message != OVERRIDDEN {
        return 0;
    }

    let value = format!("OVERRIDE {}\0", REVISION.load(Ordering::SeqCst));
    let bytes = value.as_bytes();

    if bytes.len() > capacity {
        return 0;
    }

    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr().cast(), text, bytes.len()) };

    1
}

fn message_batch(view: i32, message: u64, text: &[u8]) -> Vec<u8> {
    message_batch_at(view, TEXT_NODE, message, text)
}

fn message_batch_at(view: i32, node: i32, message: u64, text: &[u8]) -> Vec<u8> {
    let properties = current();
    let mut out = Out::batch();
    out.put8(1);
    out.put(&view.to_le_bytes());
    out.put16(4);
    out.put(b"view");
    out.put16(1);
    out.prop_string(
        properties.accessibility_id,
        format!("message.content:{message}").as_bytes(),
    );
    out.put8(1);
    out.put(&node.to_le_bytes());
    out.put16(4);
    out.put(b"text");
    out.put16(1);
    out.put16(properties.spans);
    out.put8(7);
    out.put32(1);
    out.put8(8);
    out.put32(1);
    out.prop_string(properties.text, text);
    out.put8(3);
    out.put(&view.to_le_bytes());
    out.put32(1);
    out.put(&node.to_le_bytes());
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn recycle_batch(view: i32, message: u64, text: Option<&[u8]>) -> Vec<u8> {
    let properties = current();
    let mut out = Out::batch();
    out.put8(2);
    out.put(&view.to_le_bytes());
    out.put16(1);
    out.prop_string(
        properties.accessibility_id,
        format!("message.content:{message}").as_bytes(),
    );

    if let Some(text) = text {
        out.put8(2);
        out.put(&TEXT_NODE.to_le_bytes());
        out.put16(1);
        out.put16(properties.spans);
        out.put8(7);
        out.put32(1);
        out.put8(8);
        out.put32(1);
        out.prop_string(properties.text, text);
    }

    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn track(bytes: &[u8]) {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut expanded_length = 0;

    let expanded = unsafe {
        wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut expanded_length,
        )
    };

    assert!(expanded.is_null());
    let mut out = Out::default();
    let mut changed = 0;

    unsafe {
        wire_message_texts(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };

    out.discard();
}

fn refreshed() -> Vec<u8> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_wire_refresh_message_texts(&mut buffer) } == 0 {
        return Vec::new();
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_wire_buffer_free(&mut buffer) };

    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn a_reused_text_node_keeps_its_new_message() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    astral_wire_set_message_text_provider(Some(provide));
    track(&message_batch(10, OVERRIDDEN, b"first"));
    REVISION.store(1, Ordering::SeqCst);
    assert!(contains(&refreshed(), b"OVERRIDE 1"));
    track(&message_batch(12, REUSED_BY, b"second"));
    REVISION.store(2, Ordering::SeqCst);
    assert!(!contains(&refreshed(), b"OVERRIDE"));
    astral_wire_set_message_text_provider(None);
}

#[test]
fn a_recycled_cell_shows_its_new_message() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    astral_wire_set_message_text_provider(Some(provide));
    track(&message_batch(10, OVERRIDDEN, b"first"));
    REVISION.store(1, Ordering::SeqCst);
    assert!(contains(&refreshed(), b"OVERRIDE 1"));
    track(&recycle_batch(10, RECYCLED_TO, Some(b"third")));
    REVISION.store(2, Ordering::SeqCst);
    assert!(!contains(&refreshed(), b"OVERRIDE"));
    astral_wire_set_message_text_provider(None);
}

#[test]
fn a_recycled_cell_with_the_same_text_follows_its_view() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    astral_wire_set_message_text_provider(Some(provide));
    track(&message_batch(10, OVERRIDDEN, b"same"));
    REVISION.store(1, Ordering::SeqCst);
    assert!(contains(&refreshed(), b"OVERRIDE 1"));
    track(&recycle_batch(10, RECYCLED_TO, None));
    REVISION.store(2, Ordering::SeqCst);
    assert!(!contains(&refreshed(), b"OVERRIDE"));
    astral_wire_set_message_text_provider(None);
}

#[test]
fn a_transform_runs_once_until_transforms_change() {
    let _serial = SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    astral_wire_set_span_transformer(Some(mark_spans));
    track(&message_batch_at(
        30,
        TRANSFORMED_NODE,
        TRANSFORMED,
        b"cached",
    ));
    let first = TRANSFORM_CALLS.load(Ordering::SeqCst);
    assert!(first >= 1);
    refreshed();
    refreshed();
    assert_eq!(TRANSFORM_CALLS.load(Ordering::SeqCst), first);
    astral_wire_invalidate_transforms();
    refreshed();
    assert_eq!(TRANSFORM_CALLS.load(Ordering::SeqCst), first + 1);
    astral_wire_set_span_transformer(None);
}
