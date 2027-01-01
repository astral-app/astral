use super::fast_map::HashMap;
use super::tag::{Op, Tag};
use core::ffi::{CStr, c_char, c_int};
use std::sync::Mutex;

use super::format::{Span, batch_of, child, spans_of, type_is};
use super::mentions::{Unresolved, decorated, spans_property};
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::properties;
use super::tween::wire_tween_fade;

pub type TextProvider = unsafe fn(u64, *mut c_char, usize, *mut c_char, usize) -> c_int;

pub type SpanTransformer = unsafe fn(u64, *const u8, usize, *mut *mut u8, *mut usize) -> c_int;

use super::patch::wire_mark_refresh_busy;
use super::refresh_scope;

unsafe extern "C" {
    fn free(pointer: *mut core::ffi::c_void);
}

const MAX_TRACKED: usize = 512;
const MAX_OVERRIDE: usize = 8192;
const MAX_NOTE: usize = 64;
const MAX_TIME: usize = 48;
const NOTE_COLOR: u32 = 0x99FF_FFFF;
const TIME_SCALE: f64 = 0.75;
const FNV_OFFSET: u64 = 1_469_598_103_934_665_603;
const FNV_PRIME: u64 = 1_099_511_628_211;

#[derive(Default)]
struct TrackedText {
    node: i32,
    drawn: Vec<u8>,
    decorated_at: u64,
    original: Vec<u8>,
    applied: u64,
    overridden: bool,
    transformed: Option<Transformed>,
}

struct Transformed {
    source: u64,
    generation: u64,
    spans: Option<Vec<u8>>,
}

static TEXTS: Mutex<Option<HashMap<u64, TrackedText>>> = Mutex::new(None);
static TRANSFORM_GENERATION: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);

pub fn astral_wire_invalidate_transforms() {
    TRANSFORM_GENERATION.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
}

fn transform_generation() -> u64 {
    TRANSFORM_GENERATION.load(core::sync::atomic::Ordering::Relaxed)
}

static PROVIDER: crate::abi::Callback = crate::abi::Callback::new();
static TRANSFORMER: crate::abi::Callback = crate::abi::Callback::new();

pub fn astral_wire_set_message_text_provider(provider: Option<TextProvider>) {
    PROVIDER.set(provider);
}

pub fn astral_wire_set_span_transformer(transformer: Option<SpanTransformer>) {
    TRANSFORMER.set(transformer);
}

fn provider() -> Option<TextProvider> {
    PROVIDER.get::<TextProvider>()
}

fn transformer() -> Option<SpanTransformer> {
    TRANSFORMER.get::<SpanTransformer>()
}

fn fnv(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let hash = fnv(FNV_OFFSET, bytes);

    if hash == 0 { 1 } else { hash }
}

fn hash_of(text: &[u8], note: &[u8]) -> u64 {
    let hash = fnv((fnv(FNV_OFFSET, text) ^ 0xff).wrapping_mul(FNV_PRIME), note);

    if hash == 0 { 1 } else { hash }
}

fn with_texts<T>(work: impl FnOnce(&mut HashMap<u64, TrackedText>) -> T) -> Option<T> {
    let mut texts = TEXTS.lock().ok()?;

    Some(work(texts.get_or_insert_with(HashMap::default)))
}

fn text_for(texts: &mut HashMap<u64, TrackedText>, message: u64) -> &mut TrackedText {
    if texts.len() >= MAX_TRACKED
        && !texts.contains_key(&message)
        && let Some(evicted) = texts.keys().next().copied()
    {
        texts.remove(&evicted);
    }

    texts.entry(message).or_default()
}

fn content_message(bytes: *const u8, spans: &[Span], id: i32) -> u64 {
    super::content_views::message_of(bytes, spans, id).unwrap_or(0)
}

fn put_time_span(out: &mut Out, time: &[u8]) {
    let properties = properties::current();
    let mut spaced = b"   ".to_vec();
    spaced.extend_from_slice(time);
    out.put_tag(Tag::Map);
    out.put32(3);
    out.prop_string(properties.text, &spaced);
    out.put16(properties.color);
    out.put_tag(Tag::Long);
    out.put(&i64::from(NOTE_COLOR).to_le_bytes());
    out.prop_number(properties.scale, TIME_SCALE);
}

fn put_override(out: &mut Out, node: i32, text: &[u8], note: &[u8], time: &[u8]) {
    let properties = properties::current();
    out.update(node, 1);
    out.put16(properties.spans);
    out.put_tag(Tag::Array);
    out.put32(if note.is_empty() { 1 } else { 2 } + u32::from(!time.is_empty()));
    out.put_tag(Tag::Map);
    out.put32(1);
    out.prop_string(properties.text, text);

    if !note.is_empty() {
        let mut suffix = b" (".to_vec();
        suffix.extend_from_slice(note);
        suffix.push(b')');
        out.put_tag(Tag::Map);
        out.put32(2);
        out.prop_string(properties.text, &suffix);
        out.put16(properties.color);
        out.put_tag(Tag::Long);
        out.put(&i64::from(NOTE_COLOR).to_le_bytes());
    }

    if !time.is_empty() {
        put_time_span(out, time);
    }
}

fn put_spans_with_time(out: &mut Out, node: i32, spans: &[u8], time: &[u8]) -> bool {
    if spans.len() < 5 || spans[0] != Tag::Array {
        return false;
    }

    let count = u32::from_le_bytes([spans[1], spans[2], spans[3], spans[4]]);
    out.update(node, 1);
    out.put16(properties::current().spans);
    out.put_tag(Tag::Array);
    out.put32(count + 1);
    out.put(&spans[5..]);
    put_time_span(out, time);

    true
}

fn put_spans(out: &mut Out, node: i32, spans: &[u8]) {
    out.update(node, 1);
    out.put16(properties::current().spans);
    out.put(spans);
}

fn start_fade(out: &mut Out, node: i32) {
    let opacity = if wire_tween_fade(node) { 0.0 } else { 1.0 };
    out.update(node, 1);
    out.prop_number(properties::current().opacity, opacity);
}

fn provided_text(message: u64) -> Option<(Vec<u8>, Vec<u8>)> {
    let provider = provider()?;
    let mut text = vec![0 as c_char; MAX_OVERRIDE];
    let mut note = vec![0 as c_char; MAX_NOTE];

    if unsafe {
        provider(
            message,
            text.as_mut_ptr(),
            MAX_OVERRIDE,
            note.as_mut_ptr(),
            MAX_NOTE,
        )
    } == 0
    {
        return None;
    }

    text[MAX_OVERRIDE - 1] = 0;
    note[MAX_NOTE - 1] = 0;
    let text = unsafe { CStr::from_ptr(text.as_ptr()) }.to_bytes().to_vec();
    let note = unsafe { CStr::from_ptr(note.as_ptr()) }.to_bytes().to_vec();

    (!text.is_empty()).then_some((text, note))
}

fn inline_time(message: u64) -> Vec<u8> {
    let time = super::decorate::inline_time(message);

    if time.len() < MAX_TIME {
        time
    } else {
        Vec::new()
    }
}

fn transformed_spans(text: &mut TrackedText, message: u64) -> Option<Vec<u8>> {
    let transformer = transformer()?;

    if text.original.is_empty() {
        return None;
    }

    let source = hash_bytes(&text.original);
    let generation = transform_generation();

    if let Some(cached) = text
        .transformed
        .as_ref()
        .filter(|cached| cached.source == source && cached.generation == generation)
    {
        return cached.spans.clone();
    }

    let mut result: *mut u8 = core::ptr::null_mut();
    let mut length = 0;

    let outcome = unsafe {
        transformer(
            message,
            text.original.as_ptr(),
            text.original.len(),
            &mut result,
            &mut length,
        )
    };

    let produced = (!result.is_null())
        .then(|| unsafe { core::slice::from_raw_parts(result, length) }.to_vec());

    if !result.is_null() {
        unsafe { free(result.cast()) };
    }

    match (outcome, produced) {
        (outcome, _) if outcome < 0 => {
            wire_mark_refresh_busy();
            text.transformed
                .as_ref()
                .filter(|cached| cached.source == source)
                .and_then(|cached| cached.spans.clone())
        }
        (outcome, produced) => {
            let spans = produced.filter(|_| outcome > 0);
            text.transformed = Some(Transformed {
                source,
                generation,
                spans: spans.clone(),
            });
            spans
        }
    }
}

fn apply(out: &mut Out, text: &mut TrackedText, message: u64, force: bool) -> bool {
    let provided = provided_text(message);
    let time = inline_time(message);

    let transformed = if provided.is_none() {
        transformed_spans(text, message)
    } else {
        None
    };

    if provided.is_some() || !time.is_empty() || transformed.is_some() {
        let base = transformed.clone().unwrap_or_else(|| text.original.clone());

        let hash = match (&provided, &transformed) {
            (Some((value, note)), _) => hash_of(value, note),
            (None, Some(spans)) => hash_bytes(spans),
            _ => 2,
        };

        let hash = (hash ^ hash_of(&time, b"")) | 1;

        if !force && text.applied == hash {
            return false;
        }

        let override_changed = provided.is_some() != text.overridden;

        match &provided {
            Some((value, note)) => put_override(out, text.node, value, note, &time),
            None if !time.is_empty() => {
                if !put_spans_with_time(out, text.node, &base, &time) {
                    return false;
                }
            }
            None => put_spans(out, text.node, &base),
        }

        if !force && override_changed {
            start_fade(out, text.node);
        }

        text.applied = hash;
        text.overridden = provided.is_some();
        return true;
    }

    if text.applied == 0 || text.original.is_empty() {
        return false;
    }

    put_spans(out, text.node, &text.original);

    if !force && text.overridden {
        start_fade(out, text.node);
    }

    text.applied = 0;
    text.overridden = false;

    true
}

fn outdate(text: &mut TrackedText) {
    let outdated = transform_generation().wrapping_sub(1);
    text.decorated_at = outdated;

    if let Some(cached) = text.transformed.as_mut() {
        cached.generation = outdated;
    }
}

fn redecorate(text: &mut TrackedText, message: u64) -> bool {
    let generation = transform_generation();

    if text.drawn.is_empty() || text.decorated_at == generation {
        return false;
    }

    let mut unresolved = Unresolved::default();
    let original =
        decorated(&text.drawn, message, &mut unresolved).unwrap_or_else(|| text.drawn.clone());

    if unresolved.color {
        return false;
    }

    text.decorated_at = generation;

    let changed = text.original != original;
    text.original = original;

    changed
}

pub fn adopt_spans(node: i32, message: u64, spans: &[u8], out: &mut Out) -> bool {
    with_texts(|texts| {
        let Some(text) = texts.get_mut(&message).filter(|text| text.node == node) else {
            return false;
        };

        text.original = spans.to_vec();
        apply(out, text, message, true)
    })
    .unwrap_or(false)
}

pub fn reapply_message_texts(out: &mut Out, messages: &[u64]) -> bool {
    with_texts(|texts| {
        let mut any = false;

        for message in messages {
            if let Some(text) = texts.get_mut(message)
                && text.node != 0
                && !text.original.is_empty()
            {
                any |= apply(out, text, *message, false);
            }
        }

        any
    })
    .unwrap_or(false)
}

pub unsafe fn wire_apply_message_text(out: *mut Out, message: u64) {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return;
    };

    if message == 0 {
        return;
    }

    with_texts(|texts| {
        if let Some(text) = texts.get_mut(&message)
            && text.node != 0
            && !text.original.is_empty()
        {
            apply(out, text, message, false);
        }
    });
}

fn release_nodes(texts: &mut HashMap<u64, TrackedText>, nodes: &[i32], keep: u64) {
    for (message, text) in texts.iter_mut() {
        if *message != keep && text.node != 0 && nodes.contains(&text.node) {
            text.node = 0;
            text.applied = 0;
        }
    }
}

fn removed_nodes(bytes: *const u8, spans: &[Span]) -> Vec<i32> {
    let mut removed = super::children::removed_descendants().to_vec();

    for span in spans.iter().filter(|span| span.op == Op::Remove) {
        let data = batch_of(bytes, span);
        removed.extend((0..span.child_count).map(|position| child(data, span, position)));
    }

    removed
}

fn tracked_message(texts: &HashMap<u64, TrackedText>, node: i32) -> Option<u64> {
    texts
        .iter()
        .find(|(_, text)| text.node == node)
        .map(|(message, _)| *message)
}

fn rehome(texts: &mut HashMap<u64, TrackedText>, from: u64, to: u64, node: i32) {
    let moved = texts.remove(&from).unwrap_or_default();
    release_nodes(texts, &[node], to);
    let text = text_for(texts, to);

    *text = TrackedText {
        node,
        drawn: moved.drawn,
        decorated_at: moved.decorated_at,
        original: moved.original,
        ..TrackedText::default()
    };
}

fn rehome_recycled(
    texts: &mut HashMap<u64, TrackedText>,
    bytes: *const u8,
    spans: &[Span],
    out: &mut Out,
) -> bool {
    let moved: Vec<(u64, u64, i32)> = texts
        .iter()
        .filter(|(_, text)| text.node != 0)
        .filter_map(|(message, text)| {
            let current = content_message(bytes, spans, text.node);
            (current != 0 && current != *message).then_some((*message, current, text.node))
        })
        .collect();
    let mut any = false;

    for (from, to, node) in moved {
        rehome(texts, from, to, node);

        if let Some(text) = texts.get_mut(&to)
            && !text.original.is_empty()
        {
            any |= apply(out, text, to, true);
        }
    }

    any
}

pub unsafe fn wire_message_texts(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let spans = spans_of(pointer, count);
    super::content_views::observe(bytes, spans);
    let mut update = Out::default();
    let mut any = false;
    let mut claimed: Vec<u64> = Vec::new();
    let removed = removed_nodes(bytes, spans);
    let recycled = super::content_views::retargets_content(bytes, spans);
    with_texts(|texts| {
        release_nodes(texts, &removed, 0);

        if recycled {
            any |= rehome_recycled(texts, bytes, spans, &mut update);
        }

        for span in spans {
            let data = batch_of(bytes, span);

            let message = if span.op == Op::Create && type_is(data, span, b"text") {
                let message = content_message(bytes, spans, span.id);

                if message == 0 || claimed.contains(&message) {
                    continue;
                }

                claimed.push(message);
                release_nodes(texts, &[span.id], message);
                let text = text_for(texts, message);
                text.node = span.id;
                text.applied = 0;
                message
            } else if span.op == Op::Update {
                let Some(tracked) = tracked_message(texts, span.id) else {
                    continue;
                };

                let message = match content_message(bytes, spans, span.id) {
                    0 => tracked,
                    current => current,
                };

                if message != tracked {
                    rehome(texts, tracked, message, span.id);
                }

                if let Some(text) = texts.get_mut(&message) {
                    text.applied = 0;
                }

                message
            } else {
                continue;
            };

            let Some(text) = texts.get_mut(&message) else {
                continue;
            };

            let mut unresolved = Unresolved::default();

            let Some(drawn) = spans_property(data, span) else {
                continue;
            };

            text.original =
                decorated(&drawn, message, &mut unresolved).unwrap_or_else(|| drawn.clone());
            text.drawn = drawn;
            text.decorated_at = transform_generation();
            any |= apply(&mut update, text, message, true);
        }
    });

    if any && update.failed == 0 {
        if *changed == 0 {
            out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
        }

        *changed = 1;
        out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    }

    update.discard();
}

pub unsafe fn astral_wire_refresh_message_texts(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let scope = refresh_scope::current();
    let mut out = Out::batch();
    let any = with_texts(|texts| {
        let mut any = false;

        for (message, text) in texts.iter_mut() {
            let part = refresh_scope::Part {
                message: *message,
                ..Default::default()
            };

            if text.node != 0 && refresh_scope::covers(scope.as_deref(), part) {
                if scope.is_some() {
                    outdate(text);
                }

                let redecorated = redecorate(text, *message);
                let applied = apply(&mut out, text, *message, redecorated);

                if redecorated && !applied {
                    put_spans(&mut out, text.node, &text.original);
                }

                refresh_scope::asked(scope.as_deref(), part, redecorated || applied);
                any |= redecorated || applied;
            }
        }

        any
    })
    .unwrap_or(false);

    if !any {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}
