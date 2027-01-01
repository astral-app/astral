use core::ffi::{c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use super::backdrop::wire_observe_app_gradient;
use super::children::wire_expand_child_edits;
use super::code_blocks::wire_code_blocks;
use super::composer::wire_track_composer;
use super::decorate::{wire_decorate, wire_observe, wire_observe_removals};
use super::emoji::{wire_emoji_batch, wire_reaction_emoji};
use super::format::{MAX_SPANS, Span, unknown_op, wire_scan};
use super::ids::current_channel;
use super::image_rewrite::wire_rewrite_images;
use super::images::{wire_keep_icon_colors, wire_track_images};
use super::insert::wire_insert_nodes;
use super::labels::{channel_moved, wire_relabel};
use super::media::wire_track_media;
use super::mentions::wire_decorate_mentions;
use super::motion::wire_motion;

use super::message_menu::{
    wire_channel_sheet, wire_message_menu, wire_popover_menu, wire_track_message_nodes,
};

use super::message_text::wire_message_texts;
use super::names::wire_color_names;
use super::out::{AstralWireBuffer, Out, PropertyOut, WIRE_VERSION};
use super::pages::{wire_rewrite_pages, wire_set_template_source};
use super::patch::wire_patch_nodes;
use super::profile_tabs::wire_profile_tabs;
use super::regions::wire_regions;
use super::row_order::wire_order_rows;
use super::springs::wire_observe_springs;
use super::steps::{Health, Pass, Scanned, Stage};
use super::theme::{color_changes, wire_patch_colors, wire_theme_active, wire_track_colors};

unsafe extern "C" {
    fn free(pointer: *mut c_void);
}

static STAGES: [Stage; 19] = [
    Stage::new("pages", wire_rewrite_pages),
    Stage::new("decorations", wire_decorate),
    Stage::new("view patches", wire_patch_nodes),
    Stage::new("added views", wire_insert_nodes),
    Stage::new("profile tabs", wire_profile_tabs),
    Stage::new("mentions", wire_decorate_mentions),
    Stage::new("message menu", wire_message_menu),
    Stage::new("popover menu", wire_popover_menu),
    Stage::new("channel sheet", wire_channel_sheet),
    Stage::new("name colors", wire_color_names),
    Stage::new("reaction emoji", wire_reaction_emoji),
    Stage::new("message texts", wire_message_texts),
    Stage::new("code blocks", wire_code_blocks),
    Stage::new("regions", wire_regions),
    Stage::new("app gradient", wire_observe_app_gradient),
    Stage::new("removed views", wire_observe_removals),
    Stage::new("motion", wire_motion),
    Stage::new("icon colors", wire_keep_icon_colors),
    Stage::new("ordered rows", wire_order_rows),
];

const VIEW_PATCHES: usize = 2;
const APP_GRADIENT: usize = 14;

static PASSES: [Pass; 4] = [
    Pass::new("child lists", wire_expand_child_edits),
    Pass::new("pictures", wire_rewrite_images),
    Pass::new("labels", relabelled),
    Pass::new("emoji", emoji_replaced),
];

fn healths() -> impl Iterator<Item = &'static Health> {
    PASSES
        .iter()
        .map(|pass| &pass.health)
        .chain(STAGES.iter().map(|stage| &stage.health))
}

/// How many changes were dropped because they couldn't be read.
pub fn bad_pieces() -> u32 {
    healths().map(Health::bad_pieces).sum()
}

/// The steps that don't run because too much of what they wrote couldn't be read.
pub fn steps_off() -> Vec<&'static str> {
    healths()
        .filter(|health| health.is_off())
        .map(|health| health.name)
        .collect()
}

pub fn turn_steps_off(names: &[String]) {
    for health in healths().filter(|health| names.iter().any(|name| name == health.name)) {
        health.turn_off();
    }
}

unsafe fn relabelled(
    bytes: *const u8,
    length: usize,
    spans: *mut Span,
    count: *mut usize,
    new_length: *mut usize,
) -> *mut u8 {
    unsafe { wire_relabel(bytes, length, spans, *count, new_length) }
}

unsafe fn emoji_replaced(
    bytes: *const u8,
    length: usize,
    spans: *mut Span,
    count: *mut usize,
    new_length: *mut usize,
) -> *mut u8 {
    unsafe { wire_emoji_batch(bytes, length, spans, count, new_length) }
}

static UNSUPPORTED_VERSION: AtomicI32 = AtomicI32::new(0);
static UNSUPPORTED_OP: AtomicI32 = AtomicI32::new(0);
static REWRITE_SPANS: Mutex<Vec<Span>> = Mutex::new(Vec::new());
static THEME_SPANS: Mutex<Vec<Span>> = Mutex::new(Vec::new());

pub fn astral_wire_unsupported_version() -> c_int {
    UNSUPPORTED_VERSION.load(Ordering::Relaxed)
}

pub fn astral_wire_unsupported_op() -> c_int {
    UNSUPPORTED_OP.load(Ordering::Relaxed)
}

fn with_spans<T>(spans: &Mutex<Vec<Span>>, work: impl FnOnce(&mut [Span]) -> T) -> T {
    let mut guard = spans
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if guard.len() != MAX_SPANS {
        guard.resize(MAX_SPANS, Span::default());
    }

    work(&mut guard)
}

fn empty(buffer: &mut AstralWireBuffer) {
    buffer.bytes = core::ptr::null_mut();
    buffer.length = 0;
}

fn scans(bytes: *const u8, length: usize, spans: &mut [Span]) -> Option<usize> {
    let mut count = 0;

    (unsafe { wire_scan(bytes, length, spans.as_mut_ptr(), &mut count) } == 0).then_some(count)
}

struct Expanded(Option<Out>);

impl Expanded {
    fn replace(&mut self, bytes: *mut u8, length: usize) {
        self.release();
        self.0 = Some(Out::adopt(bytes, length));
    }

    fn take(&mut self) -> Option<Out> {
        self.0.take()
    }

    fn release(&mut self) {
        if let Some(bytes) = self.0.take() {
            bytes.discard();
        }
    }
}

impl Drop for Expanded {
    fn drop(&mut self) {
        self.release();
    }
}

fn copy_of(bytes: &[u8]) -> Out {
    let mut copy = Out::default();
    copy.put(bytes);
    copy
}

fn joined(base: Option<Out>, added: Out) -> Out {
    let Some(mut base) = base else {
        return added;
    };

    base.put(added.written());
    base.failed |= added.failed;
    added.discard();
    base
}

fn note_version(bytes: &[u8]) -> bool {
    if let Some(version) = bytes
        .first()
        .copied()
        .filter(|version| *version != WIRE_VERSION)
    {
        let _ = UNSUPPORTED_VERSION.compare_exchange(
            0,
            i32::from(version),
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }

    UNSUPPORTED_VERSION.load(Ordering::Relaxed) != 0
}

fn recolored(bytes: &[u8], spans: &[Span]) -> Option<Out> {
    if wire_theme_active() == 0 {
        return None;
    }

    let changes = color_changes(bytes, spans);

    if changes.is_empty() {
        return None;
    }

    let mut copy = copy_of(bytes);

    if copy.failed != 0 {
        copy.discard();
        return None;
    }

    changes.apply(copy.written_mut());
    super::property_index::scanned(copy.written());
    Some(copy)
}

fn rewrite(original: &[u8], spans: &mut [Span], buffer: &mut AstralWireBuffer) -> bool {
    rewrite_with(&PASSES, &STAGES, original, spans, buffer)
}

fn rewrite_with(
    passes: &[Pass],
    stages: &[Stage],
    original: &[u8],
    spans: &mut [Span],
    buffer: &mut AstralWireBuffer,
) -> bool {
    if note_version(original) {
        return false;
    }

    let Some(mut count) = scans(original.as_ptr(), original.len(), spans) else {
        return false;
    };

    let unknown = unknown_op(&spans[..count]);

    if let Some(op) = unknown {
        UNSUPPORTED_OP.store(i32::from(op), Ordering::Relaxed);
    }

    let pointer = spans.as_mut_ptr();
    let mut owned = Expanded(None);
    let mut bytes = original.as_ptr();
    let mut length = original.len();
    let mut changed: c_int = 0;

    for pass in passes {
        let batch = unsafe { core::slice::from_raw_parts(bytes, length) };

        if let Some(written) = unsafe { pass.rewritten(batch, pointer, &mut count, unknown) } {
            (bytes, length) = (written.0, written.1);
            owned.replace(written.0, written.1);
            changed = 1;
        }
    }

    unsafe {
        wire_track_colors(bytes, pointer, count);
        wire_track_images(bytes, pointer, count);
        wire_track_media(bytes, pointer, count);
        wire_observe_springs(bytes, pointer, count, length);
    }

    let raw = bytes;
    let batch = unsafe { core::slice::from_raw_parts(bytes, length) };
    let recolored = recolored(batch, unsafe {
        core::slice::from_raw_parts(pointer.cast_const(), count)
    });

    if let Some(recolored) = &recolored {
        bytes = recolored.bytes;
        changed = 1;
    }

    let mut out = Out::default();

    unsafe {
        let left = current_channel();
        wire_observe(bytes, pointer, count);
        let entered = current_channel();

        if entered != left && entered != 0 {
            channel_moved(entered);
        }

        wire_track_message_nodes(bytes, pointer, count);
        wire_track_composer(bytes, pointer, count);
        wire_set_template_source(raw);

        let scanned = Scanned {
            bytes,
            length,
            spans: pointer,
            count,
        };

        for stage in stages {
            stage.add(&scanned, &mut out, &mut changed);
        }

        wire_set_template_source(core::ptr::null());
    }

    let base = match recolored {
        Some(recolored) => Some(recolored),
        None => owned.take(),
    };

    let out = joined(base, out);

    if changed == 0 || out.failed != 0 {
        out.discard();
        return false;
    }

    out.finish(buffer)
}

static NEXT_BATCH: core::sync::atomic::AtomicPtr<()> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

pub fn on_next_batch(listener: fn()) {
    NEXT_BATCH.store(listener as *mut (), Ordering::Release);
}

static BATCH_EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
static LAST_BATCH_SECONDS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

fn batch_clock() -> u64 {
    BATCH_EPOCH
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs()
}

fn note_batch() {
    LAST_BATCH_SECONDS.store(batch_clock(), Ordering::Relaxed);
}

pub fn seconds_since_batch() -> u64 {
    batch_clock().saturating_sub(LAST_BATCH_SECONDS.load(Ordering::Relaxed))
}

fn notify_next_batch() {
    let listener = NEXT_BATCH.swap(core::ptr::null_mut(), Ordering::AcqRel);

    if !listener.is_null() {
        let listener: fn() = unsafe { core::mem::transmute(listener) };
        listener();
    }
}

pub unsafe fn astral_settings_rewrite(
    bytes: *const u8,
    length: usize,
    buffer: *mut AstralWireBuffer,
) -> c_int {
    notify_next_batch();
    note_batch();

    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    empty(buffer);

    let original = if bytes.is_null() || length == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(bytes, length) }
    };

    c_int::from(with_spans(&REWRITE_SPANS, |spans| {
        rewrite(original, spans, buffer)
    }))
}

pub fn rewritten(original: &[u8]) -> Option<Vec<u8>> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if !with_spans(&REWRITE_SPANS, |spans| {
        rewrite(original, spans, &mut buffer)
    }) {
        return None;
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_wire_buffer_free(&mut buffer) };
    Some(bytes)
}

pub unsafe fn astral_wire_buffer_free(buffer: *mut AstralWireBuffer) {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return;
    };

    unsafe { free(buffer.bytes.cast()) };
    empty(buffer);
}

fn theme_page(buffer: &mut AstralWireBuffer, spans: &mut [Span]) -> c_int {
    let Some(count) = scans(buffer.bytes, buffer.length, spans) else {
        return 0;
    };

    let pointer = spans.as_ptr();
    unsafe { wire_track_colors(buffer.bytes, pointer, count) };
    let changed = c_int::from(
        wire_theme_active() != 0 && unsafe { wire_patch_colors(buffer.bytes, pointer, count) } != 0,
    );
    let mut out = Out::default();
    let mut appended: c_int = 0;

    let scanned = Scanned {
        bytes: buffer.bytes,
        length: buffer.length,
        spans: pointer,
        count,
    };

    for stage in [&STAGES[APP_GRADIENT], &STAGES[VIEW_PATCHES]] {
        unsafe { stage.add(&scanned, &mut out, &mut appended) };
    }

    if appended == 0 || out.failed != 0 {
        out.discard();
        return changed;
    }

    unsafe { free(buffer.bytes.cast()) };
    buffer.bytes = out.bytes;
    buffer.length = out.length;

    1
}

pub unsafe fn astral_wire_theme_page(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    if buffer.bytes.is_null() {
        return 0;
    }

    with_spans(&THEME_SPANS, |spans| theme_page(buffer, spans))
}

#[cfg(test)]
mod tests {
    use super::{
        AstralWireBuffer, Out, PropertyOut, Span, Stage, WIRE_VERSION, recolored, rewrite,
        rewrite_with, scans,
    };

    use core::ffi::c_int;
    use std::sync::Mutex;

    use crate::format::MAX_SPANS;
    use crate::index::{INDEXED_SPANS, with_index};
    use crate::tag::Op;
    use crate::theme::astral_wire_set_palette;

    const DISCORD_GREY: u32 = 0xFF31_3338;
    const THEMED: u32 = 0xFF10_2030;

    fn colored_rows(count: i32, color: u32) -> Vec<u8> {
        let mut out = Out::default();
        out.put8(WIRE_VERSION);

        for node in 1..=count {
            out.create(node, b"view", 1);
            out.prop_long(crate::properties::current().background, i64::from(color));
        }

        let bytes = out.to_vec();
        out.discard();
        bytes
    }

    fn use_palette() {
        unsafe { astral_wire_set_palette(&DISCORD_GREY, &THEMED, 1) };
    }

    #[test]
    fn a_batch_without_themed_colours_is_not_copied() {
        use_palette();
        let mut spans = vec![Span::default(); MAX_SPANS];

        for (color, copied) in [(0xFF00_FF00, false), (DISCORD_GREY, true)] {
            let batch = colored_rows(3, color);
            let count = scans(batch.as_ptr(), batch.len(), &mut spans).expect("a batch");
            let copy = recolored(&batch, &spans[..count]);
            assert_eq!(copy.is_some(), copied);

            if let Some(copy) = copy {
                assert_eq!(copy.written(), colored_rows(3, THEMED));
                copy.discard();
            }
        }
    }

    const BATCH_NODE: i32 = 41;
    const ADDED_NODE: i32 = 42;
    const NO_OPERATION: u8 = 0xEE;

    static NOTED: Mutex<Vec<i32>> = Mutex::new(Vec::new());

    unsafe fn put_batch(out: *mut Out, changed: *mut c_int, bytes: *const u8, length: usize) {
        unsafe {
            if *changed == 0 {
                (*out).put(core::slice::from_raw_parts(bytes, length));
            }

            *changed = 1;
        }
    }

    unsafe fn adds_a_view(
        bytes: *const u8,
        _: *const Span,
        _: usize,
        out: *mut Out,
        changed: *mut c_int,
        length: usize,
    ) {
        unsafe {
            put_batch(out, changed, bytes, length);
            (*out).create(ADDED_NODE, b"view", 0);
        }
    }

    unsafe fn writes_too_little(
        bytes: *const u8,
        spans: *const Span,
        count: usize,
        out: *mut Out,
        changed: *mut c_int,
        length: usize,
    ) {
        let mut noted = NOTED.lock().expect("noted views");

        for span in unsafe { core::slice::from_raw_parts(spans, count) } {
            if span.op == Op::Create {
                noted.push(span.id);
            } else if span.op == Op::Remove {
                let batch = crate::format::batch_of(bytes, span);
                noted.retain(|node| {
                    (0..span.child_count)
                        .all(|position| crate::format::child(batch, span, position) != *node)
                });
            }
        }

        unsafe {
            put_batch(out, changed, bytes, length);
            (*out).remove(&[ADDED_NODE]);
            (*out).length -= 1;
        }
    }

    unsafe fn writes_no_operation(
        bytes: *const u8,
        _: *const Span,
        _: usize,
        out: *mut Out,
        changed: *mut c_int,
        length: usize,
    ) {
        unsafe {
            put_batch(out, changed, bytes, length);
            (*out).put8(NO_OPERATION);
        }
    }

    #[test]
    fn unreadable_changes_are_dropped_and_their_step_is_turned_off() {
        let stages = [
            Stage::new("too little", writes_too_little),
            Stage::new("good", adds_a_view),
            Stage::new("no operation", writes_no_operation),
            Stage::new("also good", adds_a_view),
        ];
        let mut batch = Out::batch();
        batch.create(BATCH_NODE, b"view", 0);
        let mut expected = Out::default();
        expected.put(batch.written());
        expected.create(ADDED_NODE, b"view", 0);
        expected.create(ADDED_NODE, b"view", 0);
        let mut spans = vec![Span::default(); MAX_SPANS];

        for round in 1..=4 {
            let mut buffer = AstralWireBuffer {
                bytes: core::ptr::null_mut(),
                length: 0,
            };

            assert!(rewrite_with(
                &[],
                &stages,
                batch.written(),
                &mut spans,
                &mut buffer
            ));
            assert_eq!(
                unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) },
                expected.written()
            );
            unsafe { super::astral_wire_buffer_free(&mut buffer) };
            assert!(NOTED.lock().expect("noted views").is_empty());
            assert_eq!(
                stages.each_ref().map(|stage| stage.health.is_off()),
                [round >= 3, false, round >= 3, false]
            );
        }

        batch.discard();
        expected.discard();
    }

    unsafe fn cuts_the_batch(
        bytes: *const u8,
        length: usize,
        _: *mut Span,
        _: *mut usize,
        new_length: *mut usize,
    ) -> *mut u8 {
        let copy = super::copy_of(unsafe { core::slice::from_raw_parts(bytes, length - 1) });
        unsafe { *new_length = copy.length };

        copy.bytes
    }

    #[test]
    fn a_batch_a_step_broke_is_passed_on_as_it_came() {
        let passes = [super::Pass::new("cuts", cuts_the_batch)];
        let stages = [Stage::new("good", adds_a_view)];
        let mut batch = Out::batch();
        batch.create(BATCH_NODE, b"view", 0);
        let mut spans = vec![Span::default(); MAX_SPANS];

        let mut buffer = AstralWireBuffer {
            bytes: core::ptr::null_mut(),
            length: 0,
        };

        assert!(rewrite_with(
            &passes,
            &stages,
            batch.written(),
            &mut spans,
            &mut buffer
        ));
        let written = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) };
        assert!(written.starts_with(batch.written()));
        assert_eq!(passes[0].health.bad_pieces(), 1);
        assert_eq!(super::bad_pieces(), 0);
        unsafe { super::astral_wire_buffer_free(&mut buffer) };
        batch.discard();
    }

    #[test]
    fn the_check_of_the_result_does_not_index_it() {
        use_palette();
        let rows = i32::try_from(INDEXED_SPANS).expect("a count") + 4;
        let batch = colored_rows(rows, DISCORD_GREY);
        let mut spans = vec![Span::default(); MAX_SPANS];

        let mut buffer = AstralWireBuffer {
            bytes: core::ptr::null_mut(),
            length: 0,
        };

        assert!(rewrite(&batch, &mut spans, &mut buffer));
        assert_eq!(spans[0].op, Op::Create as u8);
        assert_eq!(crate::index::fills(), 1);
        assert_eq!(
            with_index(spans.as_ptr(), rows as usize, |index| index.creation(rows)),
            Some(Some(rows as usize - 1))
        );
        unsafe { super::astral_wire_buffer_free(&mut buffer) };
    }
}
