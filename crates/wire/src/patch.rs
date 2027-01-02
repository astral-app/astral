use super::fast_map::HashMap;
use super::tag::{Op, Tag};
use core::ffi::{c_char, c_int};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::abi::{
    AstralNodePatch, AstralPatchTarget, Callback, PATCH_BACKGROUND, PATCH_BORDER, PATCH_EVENTS,
    PATCH_GRADIENT, PATCH_HIDDEN, PATCH_LABEL_COLOR, PATCH_LABEL_TEXT, PATCH_LABEL_TINT,
    PATCH_MARGIN, PATCH_NO_HOLES, PATCH_OPACITY, PATCH_PADDING, PATCH_RADIUS, PATCH_REVERSE,
    PATCH_SEE_THROUGH, PATCH_SELECTABLE, PATCH_SIZE_SCALE, PATCH_TEXT_COLOR, PATCH_TEXT_SCALE,
    current_channel, wire_message_author, wire_row_message,
};

use super::cursor::Cursor;
use super::format::{Span, batch_of, child, spans_of, type_is, wire_child_list, wire_creation};
use super::ids::parse_id;
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::owned_nodes::OwnedNodes;
use super::prefixes::Prefixes;
use super::properties::{self, AstralWireProperties};
use super::property_kinds;
use super::relative::Elements;
use super::saved_props::{Saved, SavedProps};

pub type NodePatcher = unsafe fn(*const AstralPatchTarget, *mut AstralNodePatch) -> c_int;

const MAX_PREFIX_LENGTH: usize = 256;
const PATCHED_CAPACITY: usize = 4096;
const ORDER_SLACK: usize = 4;
const SEEN_CAPACITY: usize = 4096;
const UNNAMED_CAPACITY: usize = 8192;
const RAW_CAPACITY: usize = 40;
const EVENTS_CAPACITY: usize = 512;
const OUTLINE_CAPACITY: usize = 512;
const SLOTS: usize = Slot::ALL.len();
const VOICE_MESSAGE: &[u8] = b"Record Voice Message";
const COMPOSER_SEND: &[u8] = b"send";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Background,
    Radius,
    Opacity,
    Padding,
    Margin,
    BorderColor,
    BorderWidth,
    TextColor,
    Width,
    Height,
    Clip,
    Gradient,
    Flex,
    MinWidth,
    Hidden,
    Outline,
    Events,
}

impl Slot {
    const ALL: [Slot; 17] = [
        Slot::Background,
        Slot::Radius,
        Slot::Opacity,
        Slot::Padding,
        Slot::Margin,
        Slot::BorderColor,
        Slot::BorderWidth,
        Slot::TextColor,
        Slot::Width,
        Slot::Height,
        Slot::Clip,
        Slot::Gradient,
        Slot::Flex,
        Slot::MinWidth,
        Slot::Hidden,
        Slot::Outline,
        Slot::Events,
    ];

    const fn index(self) -> usize {
        self as usize
    }

    const fn capacity(self) -> usize {
        match self {
            Slot::Events => EVENTS_CAPACITY,
            Slot::Outline => OUTLINE_CAPACITY,
            _ => RAW_CAPACITY,
        }
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }

    const fn property(self, properties: &AstralWireProperties) -> u16 {
        match self {
            Slot::Background => properties.background,
            Slot::Radius => properties.radius,
            Slot::Opacity => properties.opacity,
            Slot::Padding => properties.padding,
            Slot::Margin => properties.margin,
            Slot::BorderColor => properties.border_color,
            Slot::BorderWidth => properties.border_width,
            Slot::TextColor => properties.color,
            Slot::Width => properties.width,
            Slot::Height => properties.height,
            Slot::Clip => properties.clip,
            Slot::Flex => properties.flex,
            Slot::MinWidth => properties.min_width,
            Slot::Hidden => properties.hidden,
            Slot::Outline => properties.clip_outline,
            Slot::Events => properties.on,
            Slot::Gradient => properties.background_gradient,
        }
    }
}

const SCALED_CAPACITY: usize = 2048;
const LABEL_DEPTH: u32 = 3;
const LABEL_NODES: usize = 32;
const LABELED_CAPACITY: usize = 1024;
const LABEL_FIELDS: u32 = PATCH_LABEL_TEXT | PATCH_LABEL_COLOR | PATCH_LABEL_TINT;
const SCALE_DEPTH: u32 = 8;
const SCALE_NODES: usize = 256;
const TEXT_SIZES_CAPACITY: usize = 16384;
const OWNER_DEPTH: usize = 32;
const WRAPPER_DEPTH: usize = 4;
pub const IDENTIFIER_LENGTH: usize = 128;
pub const TYPE_LENGTH: usize = 16;

#[derive(Clone, Default)]
struct RawProp {
    tag: u8,
    value: Vec<u8>,
}

const MOST_LEADS: usize = 8;

#[derive(Clone, PartialEq)]
struct Lead {
    identifier: Vec<u8>,
    path: Vec<u8>,
}

#[derive(Clone, Default)]
struct Patched {
    checked: Option<bool>,
    identifier: Vec<u8>,
    kind: Vec<u8>,
    /// The elements whose paths lead here, when the node is also patched as itself or by another path.
    led_from: Vec<Lead>,
    applied: u32,
    saved: SavedProps,
    props: Vec<u16>,
    awaited: Vec<u16>,
    originals: [Option<RawProp>; SLOTS],
    see_through: Vec<i32>,
    background: u32,
    cleared: bool,
    written: Option<AstralNodePatch>,
}

impl Patched {
    fn is_found_by_path(&self) -> bool {
        self.kind
            .first()
            .is_some_and(|step| super::relative::is_step(*step))
            || super::relative::is_relative(&self.kind)
    }

    /// The node's own identifier, which a node found by a path only has in Discord's tree.
    fn own_identifier(&self, id: i32) -> Cow<'_, [u8]> {
        if !self.is_found_by_path() {
            return Cow::Borrowed(&self.identifier);
        }

        Cow::Owned(
            super::children::node_record(id)
                .map(|record| record.identifier.into_bytes())
                .unwrap_or_default(),
        )
    }

    fn add_lead(&mut self, lead: Lead) {
        let is_known = self.led_from.contains(&lead)
            || (self.identifier == lead.identifier && self.kind == lead.path);

        if !is_known && self.led_from.len() < MOST_LEADS {
            self.led_from.push(lead);
        }
    }

    /// What addons can know the node by: itself and the paths that lead to it, as identifiers and types.
    fn names(&self) -> impl Iterator<Item = (&[u8], &[u8])> {
        let leads = self
            .led_from
            .iter()
            .map(|lead| (lead.identifier.as_slice(), lead.path.as_slice()));

        core::iter::once((self.identifier.as_slice(), self.kind.as_slice())).chain(leads)
    }

    /// Takes over what paths leading here asked for, and what has to be put back once they stop.
    fn take_over(&mut self, mut replaced: Patched) {
        if replaced.is_found_by_path() {
            self.add_lead(Lead {
                identifier: core::mem::take(&mut replaced.identifier),
                path: core::mem::take(&mut replaced.kind),
            });
        }

        for lead in replaced.led_from {
            self.add_lead(lead);
        }

        self.applied |= replaced.applied;

        for property in replaced.props {
            if !self.props.contains(&property) {
                self.props.push(property);
            }
        }
    }
}

struct ScaledText {
    base: Option<f64>,
    scaled: bool,
    scale: f64,
    selectable: bool,
}

#[derive(Default)]
struct Labeled {
    image: bool,
    text: Option<RawProp>,
    color: Option<RawProp>,
    applied: bool,
}

#[derive(Default)]
struct State {
    prefixes: Arc<PatchPrefixes>,
    patched: HashMap<i32, Patched>,
    seen: HashMap<i32, Patched>,
    /// What Discord gave the elements without an identifier, for a path that leads there later.
    unnamed: HashMap<i32, SavedProps>,
    scaled: OwnedNodes<ScaledText>,
    labeled: OwnedNodes<Labeled>,
    wrappers: HashMap<i32, Vec<(i32, Patched)>>,
    orphaned: HashMap<i32, Patched>,
    known_wrappers: HashMap<i32, Patched>,
    busy_nodes: Vec<i32>,
    refresh_all: bool,
    anchors: HashMap<i32, Vec<u8>>,
    /// The elements with a path through the children of another, by that other.
    led_through: HashMap<i32, Vec<i32>>,
    order: std::collections::VecDeque<i32>,
    text_sizes: HashMap<i32, Option<f64>>,
}

fn make_room(state: &mut State, keep: i32) {
    if state.patched.contains_key(&keep) {
        return;
    }

    while state.patched.len() >= PATCHED_CAPACITY {
        let Some(oldest) = state.order.pop_front() else {
            break;
        };

        if oldest != keep {
            state.patched.remove(&oldest);
        }
    }
}

fn insert_patched(state: &mut State, id: i32, mut patched: Patched) {
    make_room(state, id);

    if let Some(replaced) = state.patched.get_mut(&id).map(core::mem::take) {
        patched.take_over(replaced);
    }

    if !state.patched.contains_key(&id) {
        state.order.push_back(id);

        if state.order.len() > PATCHED_CAPACITY * ORDER_SLACK {
            let live: super::fast_map::HashSet<i32> = state.patched.keys().copied().collect();
            state.order.retain(|node| live.contains(node));
        }
    }

    state.patched.insert(id, patched);
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn forget_node(state: &mut State, gone: i32) {
    orphan_wrappers(state, gone);
    state.patched.remove(&gone);
    state.seen.remove(&gone);
    state.unnamed.remove(&gone);
    state.scaled.forget(gone);
    state.anchors.remove(&gone);
    state.led_through.remove(&gone);
    state.text_sizes.remove(&gone);
    state.labeled.forget(gone);
    state.known_wrappers.remove(&gone);
}

fn forget_removed(state: &mut State, bytes: *const u8, spans: &[Span]) {
    for gone in super::children::removed_descendants().iter() {
        forget_node(state, *gone);
    }

    for span in spans.iter().filter(|span| span.op == Op::Remove) {
        let data = batch_of(bytes, span);

        for position in 0..span.child_count {
            forget_node(state, child(data, span, position));
        }
    }
}

/// The selectors an addon registered while a batch was being patched, which the next use of the state takes over.
static NEXT_PREFIXES: Mutex<Option<Arc<PatchPrefixes>>> = Mutex::new(None);

static PATCHER: Callback = Callback::new();
static REFRESH_BUSY: AtomicBool = AtomicBool::new(false);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    let mut state = STATE.lock().ok()?;
    let state = state.get_or_insert_with(State::default);
    take_prefixes(state);

    Some(work(state))
}

/// Does `work` unless a batch is being patched, which asks addons while it holds the state.
fn with_idle_state<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    let mut state = STATE.try_lock().ok()?;
    let state = state.get_or_insert_with(State::default);
    take_prefixes(state);

    Some(work(state))
}

fn take_prefixes(state: &mut State) {
    let next = NEXT_PREFIXES.lock().ok().and_then(|mut next| next.take());

    if let Some(prefixes) = next {
        state.prefixes = prefixes;

        if promote_seen(state) {
            state.refresh_all = true;
            wire_mark_refresh_busy();
        }
    }
}

pub fn wire_mark_refresh_busy() {
    REFRESH_BUSY.store(true, Ordering::Relaxed);
}

pub fn refresh_busy() -> bool {
    REFRESH_BUSY.load(Ordering::Relaxed)
}

pub fn astral_wire_take_refresh_busy() -> c_int {
    c_int::from(REFRESH_BUSY.swap(false, Ordering::Relaxed))
}

pub fn astral_wire_set_node_patcher(patcher: Option<NodePatcher>) {
    PATCHER.set(patcher);
}

pub unsafe fn c_strings(
    list: *const *const c_char,
    count: usize,
    max_length: usize,
) -> Vec<Vec<u8>> {
    if list.is_null() {
        return Vec::new();
    }

    unsafe { core::slice::from_raw_parts(list, count) }
        .iter()
        .filter(|text| !text.is_null())
        .map(|text| {
            unsafe { core::ffi::CStr::from_ptr(*text) }
                .to_bytes()
                .to_vec()
        })
        .filter(|text| !text.is_empty() && text.len() < max_length)
        .collect()
}

pub unsafe fn astral_wire_set_patch_prefixes(prefixes: *const *const c_char, count: usize) {
    let prefixes = unsafe { c_strings(prefixes, count, MAX_PREFIX_LENGTH) };
    TEXT_SUFFIXES.store(
        prefixes
            .iter()
            .any(|prefix| within_inner(prefix).starts_with(TEXT_SUFFIX_PREFIX)),
        core::sync::atomic::Ordering::Relaxed,
    );
    let sources = prefixes
        .iter()
        .filter_map(|prefix| within_inner(prefix).strip_prefix(SOURCE_PREFIX))
        .collect();
    let prefixes = Arc::new(PatchPrefixes::new(&prefixes));

    if let Ok(mut stored) = SOURCE_PREFIXES.write() {
        *stored = sources;
    }

    if let Ok(mut next) = NEXT_PREFIXES.lock() {
        *next = Some(prefixes);
    }

    if with_idle_state(|_| ()).is_none() {
        wire_mark_refresh_busy();
    }
}

fn retry_later(state: &mut State, id: i32) {
    if !state.busy_nodes.contains(&id) {
        state.busy_nodes.push(id);
    }

    wire_mark_refresh_busy();
}

fn note_known_anchors(state: &mut State) {
    let known: Vec<(i32, Vec<u8>)> = state
        .seen
        .iter()
        .map(|(id, seen)| (*id, seen.identifier.clone()))
        .chain(
            state
                .patched
                .iter()
                .map(|(id, patched)| (*id, patched.identifier.clone())),
        )
        .collect();

    for (id, identifier) in known {
        note_anchor(state, id, &identifier);
    }
}

fn note_led_through(state: &mut State, elements: Elements, anchor: i32, path: &[u8]) {
    for list in elements.listed_by(anchor, path) {
        let anchors = state.led_through.entry(list).or_default();

        if !anchors.contains(&anchor) {
            anchors.push(anchor);
        }
    }
}

/// Patches what Discord draws later where the paths of an element on screen lead, such as the highlight of a row.
fn patch_late_layers(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    out: &mut Out,
    changed: &mut c_int,
    length: usize,
) {
    if state.led_through.is_empty() {
        return;
    }

    let is_created = |node| !unsafe { wire_creation(spans.as_ptr(), spans.len(), node) }.is_null();
    let mut late = BTreeSet::new();

    for span in spans
        .iter()
        .filter(|span| span.op == Op::SetChildren || span.op == Op::EditChildren)
        .filter(|span| !is_created(span.id))
    {
        let Some(anchors) = state.led_through.get_mut(&span.id) else {
            continue;
        };

        let children = attached_children(span, batch_of(bytes, span));

        if children.into_iter().any(is_created) {
            anchors.retain(|anchor| {
                state.patched.contains_key(anchor) || state.seen.contains_key(anchor)
            });
            late.extend(anchors.iter().copied());
        }
    }

    for anchor in late.into_iter().filter(|anchor| !is_created(*anchor)) {
        let known = state
            .patched
            .get(&anchor)
            .or_else(|| state.seen.get(&anchor));

        if let Some(identifier) = known.map(|known| known.own_identifier(anchor).into_owned()) {
            patch_ancestors(
                state,
                bytes,
                spans,
                anchor,
                &identifier,
                out,
                changed,
                length,
            );
        }
    }
}

/// Finds the elements drawn earlier that the paths of the addons lead to.
fn promote_led_to(state: &mut State) -> bool {
    if state.prefixes.paths.is_empty() {
        return false;
    }

    let named = state.seen.iter().chain(&state.patched);
    let mut leads = Vec::new();
    let mut followed = Vec::new();

    for (id, element) in named {
        let identifier = element.own_identifier(*id);

        for (_, path) in path_matches(&state.prefixes, &identifier) {
            let target =
                super::insert::follow_path(core::ptr::null(), &[], *id, &path, &mut Vec::new());
            followed.push((*id, path.clone()));

            if target > 0 {
                leads.push((
                    target,
                    Lead {
                        identifier: identifier.to_vec(),
                        path,
                    },
                ));
            }
        }
    }

    for (id, path) in followed {
        note_led_through(state, Elements::DRAWN, id, &path);
    }

    let mut promoted = false;

    for (target, lead) in leads {
        if let Some(patched) = state.patched.get_mut(&target) {
            let known = patched.led_from.len();
            patched.add_lead(lead);
            promoted |= patched.led_from.len() > known;
            continue;
        }

        let saved = match state.seen.remove(&target) {
            Some(seen) => seen.saved,
            None => match state.unnamed.remove(&target) {
                Some(saved) => saved,
                None => continue,
            },
        };

        insert_patched(
            state,
            target,
            Patched {
                identifier: lead.identifier,
                kind: lead.path,
                originals: originals_in(&saved),
                saved,
                ..Patched::default()
            },
        );
        promoted = true;
    }

    promoted
}

fn promote_seen(state: &mut State) -> bool {
    note_known_anchors(state);
    let matching: Vec<(i32, Option<Vec<u8>>)> = state
        .seen
        .iter()
        .filter_map(|(id, seen)| {
            if key_offset(&state.prefixes, &seen.identifier).is_some() {
                return Some((*id, None));
            }

            within_identifier(state, core::ptr::null(), &[], *id, &seen.identifier)
                .map(|scoped| (*id, Some(scoped)))
        })
        .collect();
    let mut promoted = false;

    for (id, scoped) in matching {
        if let Some(mut seen) = state.seen.remove(&id) {
            if let Some(scoped) = scoped {
                seen.identifier = scoped;
            }

            insert_patched(state, id, seen);
            promoted = true;
        }
    }

    promote_led_to(state) || promoted
}

/// What a search for a drawn node found. While a batch is being patched, nobody can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Node(i32),
    Nothing,
    Busy,
}

/// The newest drawn node a registered selector covers, by its identifier and type.
pub fn newest_drawn(covers: impl Fn(&str, &str) -> bool) -> Drawn {
    with_idle_state(|state| {
        state
            .patched
            .iter()
            .filter(|(_, node)| {
                node.names().any(|(identifier, kind)| {
                    covers(
                        &String::from_utf8_lossy(identifier),
                        &String::from_utf8_lossy(kind),
                    )
                })
            })
            .map(|(id, _)| *id)
            .max()
    })
    .map_or(Drawn::Busy, |found| {
        found.map_or(Drawn::Nothing, Drawn::Node)
    })
}

pub fn wire_patching_active() -> c_int {
    let prefixes = with_state(|state| !state.prefixes.is_empty()).unwrap_or(false);

    c_int::from(PATCHER.get::<NodePatcher>().is_some() && prefixes)
}

pub fn message_of_identifier(identifier: &[u8]) -> u64 {
    if !identifier.starts_with(b"message.") {
        return 0;
    }

    identifier
        .iter()
        .position(|byte| *byte == b':')
        .map_or(0, |colon| parse_id(&identifier[colon + 1..]))
}

pub unsafe fn wire_message_of_identifier(identifier: *const c_char) -> u64 {
    if identifier.is_null() {
        return 0;
    }

    message_of_identifier(unsafe { core::ffi::CStr::from_ptr(identifier) }.to_bytes())
}

pub unsafe fn astral_wire_message_of(identifier: *const c_char) -> u64 {
    unsafe { wire_message_of_identifier(identifier) }
}

pub fn read_identifier<'a>(bytes: &'a [u8], span: &Span) -> Option<(&'a [u8], &'a [u8])> {
    let accessibility = properties::current().accessibility_id;
    let mut cursor = Cursor::new(bytes, span.start + 5);
    let type_length = cursor.read16() as usize;

    if type_length >= TYPE_LENGTH {
        return None;
    }

    let kind = cursor.take(type_length)?;
    let count = cursor.read16();

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == accessibility && tag == Tag::String {
            let length = cursor.read32() as usize;

            if length >= IDENTIFIER_LENGTH {
                return None;
            }

            return Some((cursor.take(length)?, kind));
        }

        cursor.skip_value(tag, 0);
    }

    None
}

pub const LABEL_PREFIX: &[u8] = b"label:";
pub const TEXT_SUFFIX_PREFIX: &[u8] = b"text<:";
pub const SOURCE_PREFIX: &[u8] = b"source:";
pub const WITHIN_PREFIX: &[u8] = b"within:";
const WITHIN_SEPARATOR: u8 = 0x1d;
const WITHIN_DEPTH: usize = 8;
const MAX_ANCHORS: usize = 64;

static TEXT_SUFFIXES: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static SOURCE_PREFIXES: std::sync::RwLock<Prefixes> = std::sync::RwLock::new(Prefixes::NONE);

fn source_is_patched(source: &[u8]) -> bool {
    SOURCE_PREFIXES
        .read()
        .is_ok_and(|prefixes| prefixes.matches(source))
}

fn within_inner(prefix: &[u8]) -> &[u8] {
    within_parts(prefix).map_or(prefix, |(_, inner)| inner)
}

fn within_parts(prefix: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = prefix.strip_prefix(WITHIN_PREFIX)?;
    let split = rest.iter().position(|byte| *byte == WITHIN_SEPARATOR)?;

    Some((&rest[..split], &rest[split + 1..]))
}

fn note_anchor(state: &mut State, node: i32, identifier: &[u8]) {
    if state.prefixes.is_anchor(identifier) {
        if state.anchors.len() >= MAX_ANCHORS {
            state.anchors.clear();
        }

        state.anchors.insert(node, identifier.to_vec());
    }
}

fn within_parent(bytes: *const u8, spans: &[Span], node: i32) -> i32 {
    let parent = unsafe { super::format::wire_parent_of(bytes, spans.as_ptr(), spans.len(), node) };

    if parent > 0 {
        return parent;
    }

    let edited = super::format::edited_parent_of(bytes, spans.as_ptr(), spans.len(), node);

    if edited > 0 {
        return edited;
    }

    super::children::wire_discord_parent(node)
}

fn within_identifier(
    state: &State,
    bytes: *const u8,
    spans: &[Span],
    node: i32,
    identifier: &[u8],
) -> Option<Vec<u8>> {
    if state.anchors.is_empty() {
        return None;
    }

    let mut current = node;

    for _ in 0..WITHIN_DEPTH {
        current = within_parent(bytes, spans, current);

        if current <= 0 {
            return None;
        }

        if let Some(anchor) = state.anchors.get(&current) {
            let scoped = [WITHIN_PREFIX, anchor, &[WITHIN_SEPARATOR], identifier].concat();
            return key_offset(&state.prefixes, &scoped)
                .is_some()
                .then_some(scoped);
        }
    }

    None
}

fn source_property(kind: &[u8]) -> Option<u16> {
    let properties = properties::current();

    match kind {
        b"image" | b"player" => Some(properties.uri),
        b"lottie" => Some(properties.src),
        _ => None,
    }
}

fn source_identifier(source: &[u8]) -> Vec<u8> {
    let room = IDENTIFIER_LENGTH - SOURCE_PREFIX.len() - 1;

    [SOURCE_PREFIX, &source[..source.len().min(room)]].concat()
}

fn reversed_text_identifier(text: &[u8]) -> Option<Vec<u8>> {
    (text.len() + TEXT_SUFFIX_PREFIX.len() < IDENTIFIER_LENGTH).then(|| {
        TEXT_SUFFIX_PREFIX
            .iter()
            .copied()
            .chain(text.iter().rev().copied())
            .collect()
    })
}

pub const LABEL_END: u8 = 0x1f;

fn patch_identifier<'a>(bytes: &'a [u8], span: &Span) -> Option<(Vec<u8>, &'a [u8])> {
    let properties = properties::current();
    let mut cursor = Cursor::new(bytes, span.start + 5);
    let type_length = cursor.read16() as usize;

    if type_length >= TYPE_LENGTH {
        return None;
    }

    let kind = cursor.take(type_length)?;
    let count = cursor.read16();
    let mut label = None;
    let mut text = None;
    let mut source = None;
    let wants_text = kind == b"text" && TEXT_SUFFIXES.load(core::sync::atomic::Ordering::Relaxed);

    let source_property = source_property(kind);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if wants_text && tag == Tag::String && property == properties.text {
            let length = cursor.read32() as usize;
            text = Some(cursor.take(length)?);
            continue;
        }

        if tag == Tag::String && Some(property) == source_property {
            let length = cursor.read32() as usize;
            source = Some(cursor.take(length)?);
            continue;
        }

        if tag == Tag::String
            && (property == properties.accessibility_id
                || property == properties.accessibility_label)
        {
            let length = cursor.read32() as usize;
            let text = cursor.take(length)?;

            if property == properties.accessibility_id {
                return (length < IDENTIFIER_LENGTH).then(|| (text.to_vec(), kind));
            }

            label = Some(text);
            continue;
        }

        cursor.skip_value(tag, 0);
    }

    if let Some(source) = source.filter(|source| label.is_some() && source_is_patched(source)) {
        return Some((source_identifier(source), kind));
    }

    if let Some(label) =
        label.filter(|label| label.len() + LABEL_PREFIX.len() + 1 < IDENTIFIER_LENGTH)
    {
        return Some(([LABEL_PREFIX, label, &[LABEL_END]].concat(), kind));
    }

    if let Some(source) = source {
        return Some((source_identifier(source), kind));
    }

    reversed_text_identifier(text?).map(|identifier| (identifier, kind))
}

const PATH_SEPARATOR: u8 = 0x1e;
const MAX_PATH_STEPS: usize = 8;

struct PathPrefix {
    base: Vec<u8>,
    path: Vec<u8>,
}

/// What the addons patch, sorted by how an element is found.
#[derive(Default)]
struct PatchPrefixes {
    plain: Prefixes,
    paths: Vec<PathPrefix>,
    anchors: BTreeSet<Vec<u8>>,
}

impl PatchPrefixes {
    fn new(prefixes: &[Vec<u8>]) -> Self {
        Self {
            plain: prefixes
                .iter()
                .filter(|prefix| !prefix.contains(&PATH_SEPARATOR))
                .map(Vec::as_slice)
                .collect(),
            paths: prefixes
                .iter()
                .filter_map(|prefix| path_prefix(prefix))
                .collect(),
            anchors: prefixes
                .iter()
                .filter_map(|prefix| within_parts(prefix))
                .map(|(anchor, _)| anchor.to_vec())
                .collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.plain.is_empty() && self.paths.is_empty()
    }

    fn is_anchor(&self, identifier: &[u8]) -> bool {
        self.anchors.contains(identifier)
    }
}

fn path_prefix(prefix: &[u8]) -> Option<PathPrefix> {
    let split = prefix.iter().position(|byte| *byte == PATH_SEPARATOR)?;
    let (base, path) = (&prefix[..split], &prefix[split + 1..]);
    let counted = !path.is_empty()
        && path.len() <= MAX_PATH_STEPS
        && path.iter().all(|step| super::relative::is_step(*step));

    (counted || super::relative::is_relative(path)).then(|| PathPrefix {
        base: base.to_vec(),
        path: path.to_vec(),
    })
}

fn key_offset(prefixes: &PatchPrefixes, identifier: &[u8]) -> Option<usize> {
    prefixes.plain.first_length(identifier)
}

fn path_matches(prefixes: &PatchPrefixes, identifier: &[u8]) -> Vec<(usize, Vec<u8>)> {
    prefixes
        .paths
        .iter()
        .filter(|prefix| identifier.starts_with(&prefix.base))
        .map(|prefix| (prefix.base.len(), prefix.path.clone()))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn patch_ancestors(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    anchor: i32,
    identifier: &[u8],
    out: &mut Out,
    changed: &mut c_int,
    length: usize,
) {
    let properties = properties::current();

    for (prefix, path) in path_matches(&state.prefixes, identifier) {
        note_led_through(state, Elements { bytes, spans }, anchor, &path);
        let target = super::insert::follow_path(bytes, spans, anchor, &path, &mut Vec::new());

        let Some(creation) =
            (unsafe { wire_creation(spans.as_ptr(), spans.len(), target).as_ref() })
        else {
            continue;
        };

        let mut patched = if let Some(known) = state.patched.get_mut(&target) {
            let mut known = core::mem::take(known);
            known.add_lead(Lead {
                identifier: identifier.to_vec(),
                path,
            });
            known
        } else {
            Patched {
                identifier: identifier.to_vec(),
                kind: path,
                ..Patched::default()
            }
        };

        capture_originals(
            batch_of(bytes, creation),
            creation,
            &mut patched,
            &properties,
        );
        let mut patch = AstralNodePatch::default();
        let result = call_patcher(prefix, target, &patched, &mut patch);

        if result < 0 {
            retry_later(state, target);
        }

        if result > 0 {
            if *changed == 0 {
                out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
            }

            *changed = 1;
            write_patch(out, target, &mut patched, &patch);
        }

        state.seen.remove(&target);
        state.unnamed.remove(&target);
        insert_patched(state, target, patched);
    }
}

pub fn patch_target(
    prefix_length: usize,
    identifier: &CString,
    kind: &CString,
    node: i32,
) -> AstralPatchTarget {
    checked_patch_target(prefix_length, identifier, kind, node, None)
}

fn checked_patch_target(
    prefix_length: usize,
    identifier: &CString,
    kind: &CString,
    node: i32,
    checked: Option<bool>,
) -> AstralPatchTarget {
    let mut message = message_of_identifier(identifier.as_bytes());

    if message == 0 && identifier.as_bytes() == b"message-row" {
        message = wire_row_message(node);
    }

    AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: kind.as_ptr(),
        key: prefix_length,
        message_id: message,
        author_id: if message != 0 {
            wire_message_author(message)
        } else {
            0
        },
        channel_id: current_channel(),
        parent: core::ptr::null(),
        node,
        checked: checked.map_or(-1, c_int::from),
        label: core::ptr::null(),
    }
}

fn call_patcher(
    prefix_length: usize,
    node: i32,
    patched: &Patched,
    patch: &mut AstralNodePatch,
) -> c_int {
    let Some(patcher) = PATCHER.get::<NodePatcher>() else {
        return 0;
    };

    let leads = patched
        .led_from
        .iter()
        .map(|lead| (0, lead.identifier.as_slice(), lead.path.as_slice()));
    let itself = (
        prefix_length,
        patched.identifier.as_slice(),
        patched.kind.as_slice(),
    );
    let mut answer = 0;

    for (prefix_length, identifier, kind) in leads.chain([itself]) {
        let (Ok(identifier), Ok(kind)) = (CString::new(identifier), CString::new(kind)) else {
            continue;
        };

        let target = checked_patch_target(prefix_length, &identifier, &kind, node, patched.checked);

        match unsafe { patcher(&target, patch) } {
            busy if busy < 0 => return busy,
            changed => answer = answer.max(changed),
        }
    }

    answer
}

fn checked_in(bytes: &[u8], span: &Span) -> Option<bool> {
    let wanted = properties::current().accessibility_checked;
    let (mut cursor, count) = super::format::property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && (tag == Tag::True || tag == Tag::False) {
            return Some(tag == Tag::True);
        }

        cursor.skip_value(tag, 0);
    }

    None
}

fn raw_props(bytes: &[u8], span: &Span, wanted: &[u16]) -> Vec<(u16, RawProp)> {
    let (mut cursor, count) = super::format::property_cursor(bytes, span);
    let mut found = Vec::new();

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();
        let start = cursor.offset();
        cursor.skip_value(tag, 0);

        if wanted.contains(&property)
            && let Some(value) = bytes
                .get(start..cursor.offset())
                .filter(|value| value.len() <= 512)
        {
            found.push((
                property,
                RawProp {
                    tag,
                    value: value.to_vec(),
                },
            ));
        }
    }

    found
}

fn note_label_originals(labeled: &mut Labeled, bytes: &[u8], span: &Span) {
    let properties = properties::current();

    let (text, color) = if labeled.image {
        (0, properties.tint)
    } else {
        (properties.text, properties.color)
    };

    for (property, raw) in raw_props(bytes, span, &[text, color]) {
        if property == text && text != 0 {
            labeled.text = Some(raw);
        } else if property == color {
            labeled.color = Some(raw);
        }
    }
}

fn collect_labels(labeled: &mut OwnedNodes<Labeled>, bytes: *const u8, spans: &[Span], owner: i32) {
    let mut queue = vec![(owner, 0u32)];
    let mut cursor = 0;

    while cursor < queue.len() {
        let (node, depth) = queue[cursor];
        cursor += 1;

        if let Some(created) = unsafe { wire_creation(spans.as_ptr(), spans.len(), node).as_ref() }
        {
            let data = batch_of(bytes, created);
            let image = type_is(data, created, b"image");

            if node != owner
                && (image || type_is(data, created, b"text"))
                && labeled.len() < LABELED_CAPACITY
            {
                let mut entry = Labeled {
                    image,
                    ..Labeled::default()
                };

                note_label_originals(&mut entry, data, created);
                labeled.insert(node, owner, entry);
            }
        }

        if depth >= LABEL_DEPTH {
            continue;
        }

        let Some(list) =
            (unsafe { wire_child_list(bytes, spans.as_ptr(), spans.len(), node).as_ref() })
        else {
            continue;
        };

        let data = batch_of(bytes, list);

        for position in 0..list.child_count {
            if queue.len() >= LABEL_NODES {
                break;
            }

            queue.push((child(data, list, position), depth + 1));
        }
    }
}

fn put_raw(out: &mut Out, property: u16, raw: Option<&RawProp>) {
    out.put16(property);

    match raw {
        Some(raw) => {
            out.put8(raw.tag);
            out.put(&raw.value);
        }
        None => out.put_tag(Tag::Null),
    }
}

fn label_text(patch: &AstralNodePatch) -> &[u8] {
    let length = patch
        .label_text
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(patch.label_text.len());

    unsafe { core::slice::from_raw_parts(patch.label_text.as_ptr().cast::<u8>(), length) }
}

fn write_labels(
    out: &mut Out,
    labeled: &mut OwnedNodes<Labeled>,
    owner: i32,
    patch: &AstralNodePatch,
    force: bool,
) -> bool {
    let properties = properties::current();
    let wanted = patch.fields & LABEL_FIELDS;
    let mut wrote = false;

    labeled.each_of(owner, |id, entry| {
        if wanted == 0 && !entry.applied {
            return;
        }

        if wanted != 0 && entry.applied && !force {
            return;
        }

        if entry.image {
            out.update(id, 1);

            if patch.fields & PATCH_LABEL_TINT != 0 {
                put_long(out, properties.tint, patch.label_tint);
            } else {
                put_raw(out, properties.tint, entry.color.as_ref());
            }
        } else {
            out.update(id, 2);

            if patch.fields & PATCH_LABEL_TEXT != 0 {
                out.prop_string(properties.text, label_text(patch));
            } else {
                put_raw(out, properties.text, entry.text.as_ref());
            }

            if patch.fields & PATCH_LABEL_COLOR != 0 {
                put_long(out, properties.color, patch.label_color);
            } else {
                put_raw(out, properties.color, entry.color.as_ref());
            }
        }

        entry.applied = wanted != 0;
        wrote = true;
    });

    wrote
}

fn attached_children(span: &Span, data: &[u8]) -> Vec<i32> {
    if span.op == Op::EditChildren {
        return super::format::edited_children(data, span);
    }

    (0..span.child_count)
        .map(|position| child(data, span, position))
        .collect()
}

fn promote_attached(state: &mut State, bytes: *const u8, spans: &[Span], span: &Span, data: &[u8]) {
    if state.anchors.is_empty() {
        return;
    }

    let mut promoted = false;

    for node in attached_children(span, data) {
        let Some(identifier) = state.seen.get(&node).map(|seen| seen.identifier.clone()) else {
            continue;
        };

        let Some(scoped) = within_identifier(state, bytes, spans, node, &identifier) else {
            continue;
        };

        let Some(mut seen) = state.seen.remove(&node) else {
            continue;
        };

        seen.identifier = scoped;
        insert_patched(state, node, seen);

        if !state.busy_nodes.contains(&node) {
            state.busy_nodes.push(node);
        }

        promoted = true;
    }

    if promoted {
        wire_mark_refresh_busy();
    }
}

fn remember_seen(
    state: &mut State,
    seen_in: (*const u8, &[Span]),
    span: &Span,
    identifier: &[u8],
    kind: &[u8],
) {
    if state.seen.len() >= SEEN_CAPACITY && !state.seen.contains_key(&span.id) {
        return;
    }

    let (bytes, spans) = seen_in;
    let data = batch_of(bytes, span);

    let mut seen = Patched {
        identifier: identifier.to_vec(),
        kind: kind.to_vec(),
        checked: checked_in(data, span),
        ..Patched::default()
    };

    capture_originals(data, span, &mut seen, &properties::current());

    if seen.checked.is_some() {
        collect_labels(&mut state.labeled, bytes, spans, span.id);
    }

    state.seen.insert(span.id, seen);
}

fn remember_unnamed(state: &mut State, span: &Span, data: &[u8]) {
    if state.unnamed.len() >= UNNAMED_CAPACITY && !state.unnamed.contains_key(&span.id) {
        return;
    }

    let mut saved = SavedProps::default();
    save_props(&mut saved, data, span);
    state.unnamed.insert(span.id, saved);
}

fn save_props(saved: &mut SavedProps, bytes: &[u8], span: &Span) {
    let (mut cursor, count) = super::format::property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();
        let start = cursor.offset();
        cursor.skip_value(tag, 0);

        let Some(value) = bytes.get(start..cursor.offset()) else {
            break;
        };

        saved.store(property, tag, value);
    }
}

fn originals_in(saved: &SavedProps) -> [Option<RawProp>; SLOTS] {
    let properties = properties::current();
    let mut originals: [Option<RawProp>; SLOTS] = Default::default();

    for slot in Slot::ALL {
        if let Saved::Value(tag, value) = saved.get(slot.property(&properties))
            && value.len() <= slot.capacity()
        {
            originals[slot.index()] = Some(RawProp {
                tag,
                value: value.to_vec(),
            });
        }
    }

    originals
}

fn capture_originals(
    bytes: &[u8],
    span: &Span,
    patched: &mut Patched,
    properties: &AstralWireProperties,
) {
    let (mut cursor, count) = super::format::property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();
        let start = cursor.offset();
        cursor.skip_value(tag, 0);

        let Some(value) = bytes.get(start..cursor.offset()) else {
            break;
        };

        property_kinds::learn(property, tag);
        patched.saved.store(property, tag, value);

        for slot in Slot::ALL {
            if slot.property(properties) == property && value.len() <= slot.capacity() {
                patched.originals[slot.index()] = Some(RawProp {
                    tag,
                    value: value.to_vec(),
                });
            }
        }
    }
}

fn patch_fields(patch: &AstralNodePatch) -> u32 {
    if patch.fields & PATCH_HIDDEN != 0 {
        patch.fields | PATCH_OPACITY | PATCH_PADDING | PATCH_MARGIN
    } else {
        patch.fields
    }
}

fn slot_mask(fields: u32) -> u32 {
    [
        (PATCH_BACKGROUND, Slot::Background.bit()),
        (PATCH_RADIUS, Slot::Radius.bit()),
        (PATCH_OPACITY, Slot::Opacity.bit()),
        (PATCH_PADDING, Slot::Padding.bit()),
        (PATCH_MARGIN, Slot::Margin.bit()),
        (
            PATCH_BORDER,
            Slot::BorderColor.bit() | Slot::BorderWidth.bit(),
        ),
        (PATCH_TEXT_COLOR, Slot::TextColor.bit()),
        (
            PATCH_HIDDEN,
            Slot::Width.bit()
                | Slot::Height.bit()
                | Slot::Clip.bit()
                | Slot::Flex.bit()
                | Slot::MinWidth.bit()
                | Slot::Hidden.bit(),
        ),
        (PATCH_GRADIENT, Slot::Gradient.bit()),
        (PATCH_SIZE_SCALE, Slot::Width.bit() | Slot::Height.bit()),
        (PATCH_NO_HOLES, Slot::Outline.bit()),
        (PATCH_EVENTS, Slot::Events.bit()),
    ]
    .iter()
    .filter(|(field, _)| fields & field != 0)
    .fold(0, |mask, (_, bits)| mask | bits)
}

fn put_long(out: &mut Out, property: u16, value: u32) {
    out.put16(property);
    out.put_tag(Tag::Long);
    out.put(&i64::from(value).to_le_bytes());
}

fn original_number(raw: Option<&RawProp>) -> Option<f64> {
    let raw = raw?;

    match Tag::parse(raw.tag)? {
        Tag::Double => Some(f64::from_le_bytes(raw.value.get(..8)?.try_into().ok()?)),
        Tag::Int => Some(f64::from(i32::from_le_bytes(
            raw.value.get(..4)?.try_into().ok()?,
        ))),
        _ => None,
    }
}

fn put_scaled_size(
    out: &mut Out,
    slot: Slot,
    raw: Option<&RawProp>,
    scale: f64,
    properties: &AstralWireProperties,
) {
    match original_number(raw) {
        Some(size) => out.prop_number(slot.property(properties), size * scale),
        None => put_original(out, slot, raw, properties),
    }
}

fn asked_events(original: Option<&RawProp>) -> Vec<String> {
    original
        .filter(|raw| Tag::parse(raw.tag) == Some(Tag::Array))
        .map(|raw| super::view_events::listed(&raw.value))
        .unwrap_or_default()
}

fn put_events(out: &mut Out, property: u16, wanted: u32, original: Option<&RawProp>) {
    let mut events = asked_events(original);

    for event in super::view_events::names_in(wanted) {
        if !events.contains(&event) {
            events.push(event);
        }
    }

    out.put16(property);
    out.put_tag(Tag::Array);
    out.put32(events.len() as u32);

    for event in events {
        out.put_tag(Tag::String);
        out.put_string(event.as_bytes());
    }
}

pub struct Listened {
    /// The identifiers and types addons can listen to the node by.
    pub names: Vec<(Vec<u8>, Vec<u8>)>,
    pub is_discords: bool,
}

pub fn listened(node: i32, event: &str) -> Option<Listened> {
    with_state(|state| {
        let patched = state.patched.get(&node)?;
        let written = patched.written.as_ref()?;

        if written.fields & PATCH_EVENTS == 0
            || !super::view_events::names_in(written.events)
                .iter()
                .any(|name| name == event)
        {
            return None;
        }

        Some(Listened {
            names: patched
                .names()
                .map(|(identifier, kind)| (identifier.to_vec(), kind.to_vec()))
                .collect(),
            is_discords: asked_events(patched.originals[Slot::Events.index()].as_ref())
                .iter()
                .any(|name| name == event),
        })
    })
    .flatten()
}

/// The picture an addon gave a node and Discord's own, as the values the wire holds.
fn swapped_picture(patched: &Patched) -> Option<(String, &[u8])> {
    let property = properties::current().uri;

    if !patched.props.contains(&property) {
        return None;
    }

    let props = patched.written.as_ref()?.props.as_ref()?;
    let shown = props
        .iter()
        .find(|(name, _)| properties::property_named(name) == Some(property))?
        .1
        .as_str()?;

    match patched.saved.get(property) {
        Saved::Value(tag, own) if Tag::parse(tag) == Some(Tag::String) => {
            Some((shown.to_owned(), own))
        }
        _ => None,
    }
}

/// An event about a picture an addon swapped, with the address Discord gave it. Discord waits for
/// its own address before it shows a picture as loaded.
pub fn with_own_picture(event: &[u8]) -> Option<Vec<u8>> {
    let node = i32::from_le_bytes(event.get(2..6)?.try_into().ok()?);

    with_state(|state| {
        let (shown, own) = swapped_picture(state.patched.get(&node)?)?;
        let length = u32::try_from(shown.len()).ok()?.to_le_bytes();
        let value = [&length[..], shown.as_bytes()].concat();
        let start = event.windows(value.len()).position(|part| part == value)?;
        let end = start + value.len();

        Some([&event[..start], own, &event[end..]].concat())
    })
    .flatten()
}

/// Discord's outline of a node, such as a circle, without the gaps it cuts for a status dot.
fn without_holes(outline: &RawProp, properties: &AstralWireProperties) -> Option<Vec<u8>> {
    if Tag::parse(outline.tag) != Some(Tag::Map) {
        return None;
    }

    let mut cursor = Cursor::new(&outline.value, 0);
    let count = cursor.read32();
    let mut kept = 0u32;
    let mut entries = Vec::new();

    for _ in 0..count {
        let start = cursor.offset();
        let key = cursor.read16();
        cursor.skip_tagged(1);

        if cursor.failed() {
            return None;
        }

        if key != properties.holes {
            kept += 1;
            entries.extend_from_slice(&outline.value[start..cursor.offset()]);
        }
    }

    Some([&kept.to_le_bytes()[..], &entries].concat())
}

fn put_patched(
    out: &mut Out,
    slot: Slot,
    patch: &AstralNodePatch,
    original: Option<&RawProp>,
    properties: &AstralWireProperties,
) {
    let hidden = patch.fields & PATCH_HIDDEN != 0;
    let property = slot.property(properties);

    match slot {
        Slot::Background => put_long(out, property, patch.background),
        Slot::Radius => out.prop_number(property, patch.radius),
        Slot::Opacity => out.prop_number(property, if hidden { 0.0 } else { patch.opacity }),
        Slot::Padding => out.prop_quad(property, if hidden { [0.0; 4] } else { patch.padding }),
        Slot::Margin => out.prop_quad(property, if hidden { [0.0; 4] } else { patch.margin }),
        Slot::BorderColor => put_long(out, property, patch.border_color),
        Slot::BorderWidth => out.prop_number(property, patch.border_width),
        Slot::TextColor => put_long(out, property, patch.text_color),
        Slot::Width | Slot::Height if !hidden => {
            put_scaled_size(out, slot, original, patch.size_scale, properties)
        }
        Slot::Width | Slot::Height | Slot::Flex | Slot::MinWidth => out.prop_number(property, 0.0),
        Slot::Clip | Slot::Hidden => {
            out.put16(property);
            out.put_tag(Tag::True);
        }
        Slot::Outline => match original.and_then(|raw| without_holes(raw, properties)) {
            Some(outline) => {
                out.put16(property);
                out.put_tag(Tag::Map);
                out.put(&outline);
            }
            None => put_original(out, slot, original, properties),
        },
        Slot::Events => put_events(out, property, patch.events, original),
        Slot::Gradient => unsafe {
            super::out::wire_prop_gradient(
                out,
                property,
                patch.gradient_angle,
                patch.gradient_stops.as_ptr(),
                patch.gradient_count.min(patch.gradient_stops.len() as u32),
            )
        },
    }
}

fn put_original(
    out: &mut Out,
    slot: Slot,
    raw: Option<&RawProp>,
    properties: &AstralWireProperties,
) {
    if raw.is_none() && slot == Slot::Opacity {
        out.prop_number(slot.property(properties), 1.0);
        return;
    }

    out.put16(slot.property(properties));

    match (raw, slot) {
        (Some(raw), _) => {
            out.put8(raw.tag);
            out.put(&raw.value);
        }
        (None, Slot::Hidden | Slot::Clip) => out.put_tag(Tag::False),
        (None, _) => out.put_tag(Tag::Null),
    }
}

fn reverses(patch: Option<&AstralNodePatch>) -> bool {
    patch.is_some_and(|patch| patch.fields & PATCH_REVERSE != 0)
}

fn put_child_order(out: &mut Out, id: i32, reversed: bool) {
    let mut children = super::children::discord_children(id);

    if reversed {
        children.reverse();
    }

    out.put_children(id, &children);
}

fn write_patch(out: &mut Out, id: i32, patched: &mut Patched, patch: &AstralNodePatch) -> bool {
    if patched.written.as_ref() == Some(patch) {
        return false;
    }

    let reordered = reverses(patched.written.as_ref()) != reverses(Some(patch));
    patched.written = Some(patch.clone());

    if reordered {
        put_child_order(out, id, reverses(Some(patch)));
    }

    let restyled = write_slots(out, id, patched, patch);
    let set = write_props(out, id, patched, patch);

    reordered || restyled || set
}

fn write_slots(out: &mut Out, id: i32, patched: &mut Patched, patch: &AstralNodePatch) -> bool {
    let properties = properties::current();
    let wanted = slot_mask(patch_fields(patch));
    let touched = wanted | patched.applied;

    if touched == 0 {
        return false;
    }

    out.update(id, touched.count_ones() as u16);

    for slot in Slot::ALL
        .into_iter()
        .filter(|slot| touched & slot.bit() != 0)
    {
        if wanted & slot.bit() != 0 {
            put_patched(
                out,
                slot,
                patch,
                patched.originals[slot.index()].as_ref(),
                &properties,
            );
        } else {
            put_original(
                out,
                slot,
                patched.originals[slot.index()].as_ref(),
                &properties,
            );
        }
    }

    patched.applied = wanted;
    write_see_through(out, patched, patch.fields & PATCH_SEE_THROUGH != 0);

    true
}

fn slot_of(property: u16, properties: &AstralWireProperties) -> Option<Slot> {
    Slot::ALL
        .into_iter()
        .find(|slot| slot.property(properties) == property)
}

fn chosen_props<'a>(
    patched: &mut Patched,
    patch: &'a AstralNodePatch,
    properties: &AstralWireProperties,
) -> Vec<(u16, Tag, &'a serde_json::Value)> {
    let reserved = [properties.accessibility_id, properties.on];
    let mut chosen = Vec::new();
    patched.awaited.clear();

    for (name, value) in patch.props.iter().flat_map(|props| props.iter()) {
        let Some(property) = properties::property_named(name) else {
            continue;
        };

        let is_styled =
            slot_of(property, properties).is_some_and(|slot| patched.applied & slot.bit() != 0);

        if is_styled || reserved.contains(&property) {
            continue;
        }

        let own = match patched.saved.get(property) {
            Saved::Value(tag, _) => Some(tag),
            Saved::Absent => None,
            Saved::Lost => continue,
        };

        if let Some(tag) = property_kinds::fitting(property, value, own) {
            chosen.push((property, tag, value));
        } else if !property_kinds::is_known(property) {
            patched.awaited.push(property);
        }
    }

    chosen
}

fn put_saved(out: &mut Out, property: u16, patched: &Patched, properties: &AstralWireProperties) {
    match (patched.saved.get(property), slot_of(property, properties)) {
        (Saved::Value(tag, value), _) => {
            out.put16(property);
            out.put8(tag);
            out.put(value);
        }
        (_, Some(slot)) => put_original(out, slot, None, properties),
        (_, None) => {
            out.put16(property);
            out.put_tag(Tag::Null);
        }
    }
}

fn write_props(out: &mut Out, id: i32, patched: &mut Patched, patch: &AstralNodePatch) -> bool {
    if patch.props.is_none() && patched.props.is_empty() {
        return false;
    }

    let properties = properties::current();
    let chosen = chosen_props(patched, patch, &properties);

    if !patched.awaited.is_empty() {
        AWAITS_KINDS.store(true, Ordering::Relaxed);
    }

    let restored: Vec<u16> = patched
        .props
        .iter()
        .copied()
        .filter(|property| !chosen.iter().any(|(kept, ..)| kept == property))
        .filter(|property| {
            slot_of(*property, &properties).is_none_or(|slot| patched.applied & slot.bit() == 0)
        })
        .collect();
    patched.props = chosen.iter().map(|(property, ..)| *property).collect();
    let count = chosen.len() + restored.len();

    if count == 0 {
        return false;
    }

    out.update(id, count as u16);

    for (property, tag, value) in chosen {
        out.put16(property);
        property_kinds::put_value(out, tag, value);
    }

    for property in restored {
        put_saved(out, property, patched, &properties);
    }

    true
}

/// Set while a patch waits to see what kind of value Discord gives a property.
static AWAITS_KINDS: AtomicBool = AtomicBool::new(false);

fn learn_awaited_kinds(state: &mut State, bytes: *const u8, spans: &[Span]) {
    if !AWAITS_KINDS.load(Ordering::Relaxed) {
        return;
    }

    for span in spans
        .iter()
        .filter(|span| matches!(Op::parse(span.op), Some(Op::Create | Op::Update)))
    {
        learn_kinds(batch_of(bytes, span), span);
    }

    let mut ready = Vec::new();
    let mut waits = false;

    for (id, patched) in state.patched.iter_mut() {
        if patched
            .awaited
            .iter()
            .any(|property| property_kinds::is_known(*property))
        {
            patched.written = None;
            ready.push(*id);
        } else {
            waits |= !patched.awaited.is_empty();
        }
    }

    AWAITS_KINDS.store(waits, Ordering::Relaxed);

    for id in ready {
        retry_later(state, id);
    }
}

fn learn_kinds(bytes: &[u8], span: &Span) {
    let (mut cursor, count) = super::format::property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();
        cursor.skip_value(tag, 0);

        if !cursor.failed() {
            property_kinds::learn(property, tag);
        }
    }
}

fn write_see_through(out: &mut Out, patched: &mut Patched, wanted: bool) {
    if wanted == patched.cleared || patched.see_through.is_empty() {
        return;
    }

    let background = properties::current().background;
    let color = if wanted { 0 } else { patched.background };

    for id in &patched.see_through {
        out.update(*id, 1);
        put_long(out, background, color);
    }

    patched.cleared = wanted;
}

const SEE_THROUGH_DEPTH: u32 = 4;
const SEE_THROUGH_NODES: usize = 64;

fn collect_see_through(
    bytes: *const u8,
    spans: &[Span],
    id: i32,
    background: u32,
    depth: u32,
    found: &mut Vec<i32>,
) {
    if depth > SEE_THROUGH_DEPTH || found.len() >= SEE_THROUGH_NODES {
        return;
    }

    let Some(list) = (unsafe { wire_child_list(bytes, spans.as_ptr(), spans.len(), id).as_ref() })
    else {
        return;
    };

    let background_property = properties::current().background;
    let data = batch_of(bytes, list);

    for position in 0..list.child_count {
        if found.len() >= SEE_THROUGH_NODES {
            break;
        }

        let child_id = child(data, list, position);
        let creation = unsafe { wire_creation(spans.as_ptr(), spans.len(), child_id) };
        let mut color = 0;

        if !creation.is_null()
            && unsafe {
                super::format::wire_color_property(bytes, creation, background_property, &mut color)
            } != 0
            && color == background
        {
            found.push(child_id);
        }

        collect_see_through(bytes, spans, child_id, background, depth + 1, found);
    }
}

fn write_scaled(
    out: &mut Out,
    scaled: &mut OwnedNodes<ScaledText>,
    owner: i32,
    patch: &AstralNodePatch,
) -> bool {
    let properties = properties::current();

    let scale = if patch.fields & PATCH_TEXT_SCALE != 0 {
        patch.text_scale
    } else {
        1.0
    };

    let selectable = patch.fields & PATCH_SELECTABLE != 0;
    let mut wrote = false;

    scaled.each_of(owner, |id, text| {
        let rescale = text.base.is_some()
            && !((scale == 1.0 && !text.scaled) || (text.scaled && text.scale == scale));
        let reselect = text.selectable != selectable;

        if !rescale && !reselect {
            return;
        }

        out.update(id, u16::from(rescale) + u16::from(reselect));

        if rescale {
            out.prop_number(properties.font_size, text.base.unwrap_or_default() * scale);
            text.scaled = scale != 1.0;
            text.scale = scale;
        }

        if reselect {
            out.prop_bool(properties.selectable, selectable);
            text.selectable = selectable;
        }

        wrote = true;
    });

    wrote
}

fn font_size(bytes: &[u8], span: &Span) -> Option<f64> {
    let wanted = properties::current().font_size;
    let mut cursor = Cursor::new(bytes, span.start + 5);
    let type_length = cursor.read16() as usize;
    cursor.skip(type_length);
    let count = cursor.read16();

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && tag == Tag::Double {
            return Some(f64::from_le_bytes(cursor.take(8)?.try_into().ok()?));
        }

        cursor.skip_value(tag, 0);
    }

    None
}

fn remember_text(scaled: &mut OwnedNodes<ScaledText>, node: i32, owner: i32, base: Option<f64>) {
    if scaled.len() >= SCALED_CAPACITY && !scaled.contains(node) {
        return;
    }

    scaled.insert(
        node,
        owner,
        ScaledText {
            base,
            scaled: false,
            scale: 1.0,
            selectable: false,
        },
    );
}

fn styles_texts(patched: &Patched) -> bool {
    patched
        .written
        .as_ref()
        .is_some_and(|patch| patch.fields & (PATCH_SELECTABLE | PATCH_TEXT_SCALE) != 0)
}

fn text_owner(state: &State, bytes: *const u8, spans: &[Span], node: i32) -> Option<i32> {
    let mut current = node;

    for _ in 0..OWNER_DEPTH {
        let parent =
            unsafe { super::format::wire_parent_of(bytes, spans.as_ptr(), spans.len(), current) };

        current = if parent > 0 {
            parent
        } else {
            super::children::wire_discord_parent(current)
        };

        if current <= 0 {
            return None;
        }

        if state.patched.get(&current).is_some_and(styles_texts) {
            return Some(current);
        }
    }

    None
}

fn adopt_late_texts(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    out: &mut Out,
    changed: &mut c_int,
    length: usize,
) {
    if !state.patched.values().any(styles_texts) {
        return;
    }

    let mut owners = Vec::new();

    for span in spans.iter().filter(|span| span.op == Op::Create) {
        let data = batch_of(bytes, span);

        if state.scaled.contains(span.id) || !type_is(data, span, b"text") {
            continue;
        }

        let Some(owner) = text_owner(state, bytes, spans, span.id) else {
            continue;
        };

        remember_text(&mut state.scaled, span.id, owner, font_size(data, span));

        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }

    for owner in owners {
        let Some(patch) = state
            .patched
            .get(&owner)
            .and_then(|patched| patched.written.clone())
        else {
            continue;
        };

        let mut staged = Out::default();

        if write_scaled(&mut staged, &mut state.scaled, owner, &patch) {
            if *changed == 0 {
                out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
            }

            *changed = 1;
            out.put(unsafe { core::slice::from_raw_parts(staged.bytes, staged.length) });
        }

        staged.discard();
    }
}

fn note_text_sizes(state: &mut State, bytes: *const u8, spans: &[Span]) {
    for span in spans.iter().filter(|span| span.op == Op::Create) {
        let data = batch_of(bytes, span);

        if !type_is(data, span, b"text") {
            continue;
        }

        if state.text_sizes.len() >= TEXT_SIZES_CAPACITY && !state.text_sizes.contains_key(&span.id)
        {
            state.text_sizes.clear();
        }

        state.text_sizes.insert(span.id, font_size(data, span));
    }
}

fn updated_font_size(bytes: &[u8], span: &Span) -> Option<f64> {
    let wanted = properties::current().font_size;
    let (mut cursor, count) = super::format::property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && tag == Tag::Double {
            return Some(f64::from_le_bytes(cursor.take(8)?.try_into().ok()?));
        }

        cursor.skip_value(tag, 0);
    }

    None
}

fn rescale_after_size_update(
    state: &mut State,
    span: &Span,
    data: &[u8],
    out: &mut Out,
    changed: &mut c_int,
    bytes: *const u8,
    length: usize,
) {
    let Some(size) = updated_font_size(data, span) else {
        return;
    };

    if state.text_sizes.contains_key(&span.id) {
        state.text_sizes.insert(span.id, Some(size));
    }

    let Some((owner, text)) = state.scaled.get_mut(span.id) else {
        return;
    };

    text.base = Some(size);
    text.scaled = false;
    text.scale = 1.0;

    let Some(patch) = state
        .patched
        .get(&owner)
        .and_then(|patched| patched.written.clone())
    else {
        return;
    };

    let mut staged = Out::default();

    if write_scaled(&mut staged, &mut state.scaled, owner, &patch) {
        begin_output(out, changed, bytes, length);
        out.put(unsafe { core::slice::from_raw_parts(staged.bytes, staged.length) });
    }

    staged.discard();
}

fn collect_owned_texts(
    scaled: &mut OwnedNodes<ScaledText>,
    sizes: &HashMap<i32, Option<f64>>,
    bytes: *const u8,
    spans: &[Span],
    owner: i32,
) {
    collect_texts_under(scaled, sizes, bytes, spans, owner, owner);
}

fn known_children(bytes: *const u8, spans: &[Span], node: i32) -> Vec<i32> {
    match unsafe { wire_child_list(bytes, spans.as_ptr(), spans.len(), node).as_ref() } {
        Some(list) => {
            let data = batch_of(bytes, list);
            (0..list.child_count)
                .map(|position| child(data, list, position))
                .collect()
        }
        None => super::children::discord_children(node),
    }
}

fn collect_texts_under(
    scaled: &mut OwnedNodes<ScaledText>,
    sizes: &HashMap<i32, Option<f64>>,
    bytes: *const u8,
    spans: &[Span],
    root: i32,
    owner: i32,
) {
    let mut queue = vec![(root, 0u32)];
    let mut cursor = 0;

    while cursor < queue.len() {
        let (node, depth) = queue[cursor];
        cursor += 1;

        if let Some(created) = unsafe { wire_creation(spans.as_ptr(), spans.len(), node).as_ref() }
        {
            let data = batch_of(bytes, created);

            if type_is(data, created, b"text") {
                remember_text(scaled, node, owner, font_size(data, created));
            }
        } else if let Some(size) = sizes.get(&node) {
            if scaled.contains(node) {
                scaled.set_owner(node, owner);
            } else {
                remember_text(scaled, node, owner, *size);
            }
        }

        if depth >= SCALE_DEPTH {
            continue;
        }

        for next in known_children(bytes, spans, node) {
            if queue.len() >= SCALE_NODES {
                break;
            }

            queue.push((next, depth + 1));
        }
    }
}

fn label_differs(first: &AstralNodePatch, second: &AstralNodePatch) -> bool {
    (first.fields & LABEL_FIELDS) != (second.fields & LABEL_FIELDS)
        || first.label_text != second.label_text
        || first.label_color != second.label_color
        || first.label_tint != second.label_tint
}

fn only_child_count(spans: &[Span], parent: i32) -> Option<u32> {
    spans
        .iter()
        .rev()
        .find(|span| span.op == Op::SetChildren && span.id == parent)
        .map(|span| span.child_count)
}

fn collect_wrappers(
    known: &mut HashMap<i32, Patched>,
    bytes: *const u8,
    spans: &[Span],
    id: i32,
    properties: &AstralWireProperties,
) -> Vec<(i32, Patched)> {
    let mut wrappers = Vec::new();
    let mut current = id;

    while wrappers.len() < WRAPPER_DEPTH {
        let parent =
            unsafe { super::format::wire_parent_of(bytes, spans.as_ptr(), spans.len(), current) };

        if parent <= 0 || only_child_count(spans, parent) != Some(1) {
            break;
        }

        let Some(patched) = wrapper_originals(known, bytes, spans, parent, properties) else {
            break;
        };

        wrappers.push((parent, patched));
        current = parent;
    }

    wrappers
}

fn wrapper_originals(
    known: &mut HashMap<i32, Patched>,
    bytes: *const u8,
    spans: &[Span],
    id: i32,
    properties: &AstralWireProperties,
) -> Option<Patched> {
    let creation =
        unsafe { super::format::wire_creation(spans.as_ptr(), spans.len(), id).as_ref() };

    let Some(creation) = creation else {
        return known.get(&id).map(|remembered| Patched {
            originals: remembered.originals.clone(),
            ..Patched::default()
        });
    };

    let mut patched = Patched::default();
    capture_originals(
        batch_of(bytes, creation),
        creation,
        &mut patched,
        properties,
    );

    if known.len() >= MAX_KNOWN_WRAPPERS {
        known.clear();
    }

    known.insert(id, patched.clone());

    Some(patched)
}

fn write_wrappers(
    out: &mut Out,
    wrappers: Option<&mut Vec<(i32, Patched)>>,
    patch: &AstralNodePatch,
) -> bool {
    let outer = AstralNodePatch {
        fields: patch.fields & (PATCH_HIDDEN | PATCH_SIZE_SCALE),
        size_scale: patch.size_scale,
        ..AstralNodePatch::default()
    };

    let mut wrote = false;

    for (id, patched) in wrappers.into_iter().flatten() {
        wrote |= write_patch(out, *id, patched, &outer);
    }

    wrote
}

const MAX_ORPHANED: usize = 64;
const MAX_KNOWN_WRAPPERS: usize = 64;

fn orphan_wrappers(state: &mut State, removed: i32) {
    let Some(wrappers) = state.wrappers.remove(&removed) else {
        return;
    };

    if state.orphaned.len() >= MAX_ORPHANED {
        state.orphaned.clear();
    }

    for (id, patched) in wrappers
        .into_iter()
        .filter(|(_, patched)| patched.applied != 0)
    {
        state.orphaned.insert(id, patched);
    }
}

fn take_hidden_wrapper(state: &mut State, id: i32) -> Option<Patched> {
    if let Some(orphan) = state.orphaned.remove(&id) {
        return Some(orphan);
    }

    for wrappers in state.wrappers.values_mut() {
        if let Some(position) = wrappers
            .iter()
            .position(|(wrapper, patched)| *wrapper == id && patched.applied != 0)
        {
            return Some(wrappers.remove(position).1);
        }
    }

    None
}

fn release_reparented_wrapper(
    state: &mut State,
    wrapper: i32,
    children: &[i32],
    out: &mut Out,
    changed: &mut c_int,
    bytes: *const u8,
    length: usize,
) {
    if children.is_empty() {
        return;
    }

    if let Some(mut hidden) = state.orphaned.remove(&wrapper) {
        begin_output(out, changed, bytes, length);
        write_patch(out, wrapper, &mut hidden, &AstralNodePatch::default());
        return;
    }

    let Some((owner, position)) = state.wrappers.iter().find_map(|(owner, wrappers)| {
        wrappers
            .iter()
            .position(|(id, patched)| *id == wrapper && patched.applied != 0)
            .map(|position| (*owner, position))
    }) else {
        return;
    };

    let Some(wrappers) = state.wrappers.get_mut(&owner) else {
        return;
    };

    let still_wraps = children
        .iter()
        .any(|child| *child == owner || wrappers.iter().any(|(id, _)| id == child));

    if still_wraps {
        return;
    }

    let (_, mut hidden) = wrappers.remove(position);
    begin_output(out, changed, bytes, length);
    write_patch(out, wrapper, &mut hidden, &AstralNodePatch::default());
}

fn restore_orphans(
    state: &mut State,
    wrappers: &[(i32, Patched)],
    out: &mut Out,
    changed: &mut c_int,
    bytes: *const u8,
    length: usize,
) {
    for (id, _) in wrappers {
        let Some(mut hidden) = take_hidden_wrapper(state, *id) else {
            continue;
        };

        begin_output(out, changed, bytes, length);
        write_patch(out, *id, &mut hidden, &AstralNodePatch::default());
    }
}

fn begin_output(out: &mut Out, changed: &mut c_int, bytes: *const u8, length: usize) {
    if *changed == 0 {
        out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
    }

    *changed = 1;
}

fn repatch_checked(
    state: &mut State,
    id: i32,
    checked: bool,
    bytes: *const u8,
    length: usize,
    out: &mut Out,
    changed: &mut c_int,
) {
    let prefixes = Arc::clone(&state.prefixes);

    let Some(patched) = state.patched.get_mut(&id) else {
        return;
    };

    patched.checked = Some(checked);
    let prefix = key_offset(&prefixes, &patched.identifier).unwrap_or(0);
    let mut patch = AstralNodePatch::default();

    if call_patcher(prefix, id, patched, &mut patch) < 0 {
        retry_later(state, id);
        return;
    }

    begin_output(out, changed, bytes, length);
    patched.written = None;
    write_patch(out, id, patched, &patch);
    write_wrappers(out, state.wrappers.get_mut(&id), &patch);
    write_scaled(out, &mut state.scaled, id, &patch);
    write_labels(out, &mut state.labeled, id, &patch, true);
}

fn relabel_after_child_update(
    state: &mut State,
    span: &Span,
    data: &[u8],
    bytes: *const u8,
    length: usize,
    out: &mut Out,
    changed: &mut c_int,
) {
    let Some((owner, entry)) = state.labeled.get_mut(span.id) else {
        return;
    };

    note_label_originals(entry, data, span);
    let applied = entry.applied;

    let Some(patch) = state
        .patched
        .get(&owner)
        .and_then(|patched| patched.written.clone())
    else {
        return;
    };

    if !applied || patch.fields & LABEL_FIELDS == 0 {
        return;
    }

    begin_output(out, changed, bytes, length);
    write_labels(out, &mut state.labeled, owner, &patch, true);
}

fn text_matched(identifier: &[u8]) -> bool {
    within_inner(identifier).starts_with(TEXT_SUFFIX_PREFIX)
}

fn updated_identifier(state: &State, span: &Span, data: &[u8]) -> Option<Vec<u8>> {
    let properties = properties::current();
    let known = state
        .patched
        .get(&span.id)
        .or_else(|| state.seen.get(&span.id))?;

    if matches!(known.identifier.as_slice(), VOICE_MESSAGE | COMPOSER_SEND) {
        return None;
    }

    if text_matched(&known.identifier) {
        return reversed_text_identifier(super::format::find_string(data, span, properties.text)?);
    }

    if super::identifiers::accessibility_id_cleared(data, span) {
        return Some(Vec::new());
    }

    // Discord keeps the node when it shows someone else's picture in the same place.
    if within_inner(&known.identifier).starts_with(SOURCE_PREFIX)
        && let Some(source) = source_property(&known.kind)
            .and_then(|property| super::format::find_string(data, span, property))
    {
        return Some(source_identifier(source));
    }

    let identifier = super::format::find_string(data, span, properties.accessibility_id)?;

    (identifier.len() < IDENTIFIER_LENGTH && !identifier.is_empty()).then(|| identifier.to_vec())
}

fn retarget(state: &mut State, bytes: *const u8, spans: &[Span], span: &Span, data: &[u8]) {
    if !state.patched.contains_key(&span.id) && !state.seen.contains_key(&span.id) {
        adopt_unknown(state, bytes, spans, span, data);
        return;
    }

    let Some(plain) = updated_identifier(state, span, data) else {
        return;
    };

    let identifier = if plain.is_empty() {
        plain
    } else {
        within_identifier(state, bytes, spans, span.id, &plain).unwrap_or(plain)
    };

    if !state.patched.contains_key(&span.id) {
        if key_offset(&state.prefixes, &identifier).is_none() {
            if let Some(known) = state.seen.get_mut(&span.id) {
                known.identifier = identifier;
            }

            return;
        }

        let Some(known) = state.seen.remove(&span.id) else {
            return;
        };

        insert_patched(state, span.id, known);
    }

    let Some(known) = state.patched.get_mut(&span.id) else {
        return;
    };

    if known.identifier == identifier {
        return;
    }

    let previous = core::mem::replace(&mut known.identifier, identifier);

    for lead in &mut known.led_from {
        if lead.identifier == previous {
            lead.identifier.clone_from(&known.identifier);
        }
    }

    known.written = None;
    collect_owned_texts(&mut state.scaled, &state.text_sizes, bytes, spans, span.id);
    retry_later(state, span.id);
}

fn adopt_unknown(state: &mut State, bytes: *const u8, spans: &[Span], span: &Span, data: &[u8]) {
    let properties = properties::current();

    let Some(plain) = super::format::find_string(data, span, properties.accessibility_id)
        .filter(|identifier| !identifier.is_empty() && identifier.len() < IDENTIFIER_LENGTH)
    else {
        return;
    };

    let identifier =
        within_identifier(state, bytes, spans, span.id, plain).unwrap_or_else(|| plain.to_vec());

    if key_offset(&state.prefixes, &identifier).is_none() {
        return;
    }

    let kind = super::children::node_record(span.id)
        .map(|record| record.kind.into_bytes())
        .unwrap_or_default();

    let mut patched = Patched {
        identifier,
        kind,
        checked: checked_in(data, span),
        ..Patched::default()
    };

    capture_originals(data, span, &mut patched, &properties);
    insert_patched(state, span.id, patched);
    collect_owned_texts(&mut state.scaled, &state.text_sizes, bytes, spans, span.id);
    retry_later(state, span.id);
}

fn retarget_composer_control(state: &mut State, span: &Span, data: &[u8], out: &mut Out) -> bool {
    let properties = properties::current();

    let Some(identifier) = super::format::find_string(data, span, properties.accessibility_id)
    else {
        return false;
    };

    let Some(patched) = state.patched.get_mut(&span.id) else {
        return false;
    };

    if !matches!(patched.identifier.as_slice(), VOICE_MESSAGE | COMPOSER_SEND)
        || identifier == patched.identifier
    {
        return false;
    }

    patched.identifier = identifier.to_vec();
    capture_originals(data, span, patched, &properties);
    let mut patch = AstralNodePatch::default();

    if let Some(prefix) = key_offset(&state.prefixes, identifier)
        && call_patcher(prefix, span.id, patched, &mut patch) < 0
        && !state.busy_nodes.contains(&span.id)
    {
        state.busy_nodes.push(span.id);
        wire_mark_refresh_busy();
    }

    let wrote = write_patch(out, span.id, patched, &patch);

    write_wrappers(out, state.wrappers.get_mut(&span.id), &patch) || wrote
}

fn reapply_after_update(
    state: &mut State,
    id: i32,
    bytes: *const u8,
    length: usize,
    out: &mut Out,
    changed: &mut c_int,
) {
    let Some(patched) = state.patched.get_mut(&id) else {
        return;
    };

    let Some(patch) = patched.written.take() else {
        return;
    };

    if patched.applied == 0 && patched.props.is_empty() {
        patched.written = Some(patch);
        return;
    }

    begin_output(out, changed, bytes, length);
    write_patch(out, id, patched, &patch);
}

fn remember_early_nodes(bytes: *const u8, spans: &[Span]) {
    with_state(|state| {
        forget_removed(state, bytes, spans);
        note_text_sizes(state, bytes, spans);

        for span in spans.iter().filter(|span| span.op == Op::Create) {
            let data = batch_of(bytes, span);

            let Some((identifier, kind)) = patch_identifier(data, span) else {
                remember_unnamed(state, span, data);
                continue;
            };

            note_anchor(state, span.id, &identifier);
            remember_seen(state, (bytes, spans), span, &identifier, kind);
        }
    });
}

pub unsafe fn wire_patch_nodes(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let spans = spans_of(pointer, count);

    if PATCHER.get::<NodePatcher>().is_none() {
        remember_early_nodes(bytes, spans);
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let properties = properties::current();
    with_state(|state| {
        forget_removed(state, bytes, spans);
        note_text_sizes(state, bytes, spans);

        for span in spans {
            let data = batch_of(bytes, span);

            if span.op == Op::Remove {
                continue;
            }

            if span.op == Op::Update {
                if let Some(known) = state.seen.get_mut(&span.id) {
                    capture_originals(data, span, known, &properties);
                }

                if let Some(patched) = state.patched.get_mut(&span.id) {
                    capture_originals(data, span, patched, &properties);
                }

                if let Some(saved) = state.unnamed.get_mut(&span.id) {
                    save_props(saved, data, span);
                }

                retarget(state, bytes, spans, span, data);
                rescale_after_size_update(state, span, data, out, changed, bytes, length);
                let mut retargeted = Out::default();

                if retarget_composer_control(state, span, data, &mut retargeted) {
                    begin_output(out, changed, bytes, length);
                    out.put(unsafe {
                        core::slice::from_raw_parts(retargeted.bytes, retargeted.length)
                    });
                    retargeted.discard();
                    continue;
                }

                retargeted.discard();
                let checked = checked_in(data, span);
                let flipped = checked.is_some_and(|checked| {
                    state
                        .patched
                        .get(&span.id)
                        .is_some_and(|patched| patched.checked != Some(checked))
                });

                match checked {
                    Some(checked) if flipped => {
                        repatch_checked(state, span.id, checked, bytes, length, out, changed)
                    }
                    _ => reapply_after_update(state, span.id, bytes, length, out, changed),
                }

                relabel_after_child_update(state, span, data, bytes, length, out, changed);
                continue;
            }

            if span.op == Op::SetChildren || span.op == Op::EditChildren {
                promote_attached(state, bytes, spans, span, data);
            }

            if span.op == Op::SetChildren {
                release_reparented_wrapper(
                    state,
                    span.id,
                    &attached_children(span, data),
                    out,
                    changed,
                    bytes,
                    length,
                );

                if state
                    .patched
                    .get(&span.id)
                    .is_some_and(|patched| reverses(patched.written.as_ref()))
                {
                    begin_output(out, changed, bytes, length);
                    put_child_order(out, span.id, true);
                }
            }

            if span.op != Op::Create {
                continue;
            }

            let Some((identifier, kind)) = patch_identifier(data, span) else {
                if !state.patched.contains_key(&span.id) {
                    remember_unnamed(state, span, data);
                }

                continue;
            };

            note_anchor(state, span.id, &identifier);
            let identifier =
                within_identifier(state, bytes, spans, span.id, &identifier).unwrap_or(identifier);
            let identifier = identifier.as_slice();
            patch_ancestors(
                state, bytes, spans, span.id, identifier, out, changed, length,
            );
            let prefix = key_offset(&state.prefixes, identifier).or_else(|| {
                (identifier == COMPOSER_SEND)
                    .then(|| key_offset(&state.prefixes, VOICE_MESSAGE))
                    .flatten()
            });

            let Some(prefix) = prefix else {
                remember_seen(state, (bytes, spans), span, identifier, kind);

                if matches!(identifier, VOICE_MESSAGE | COMPOSER_SEND) {
                    collect_wrappers(
                        &mut state.known_wrappers,
                        bytes,
                        spans,
                        span.id,
                        &properties,
                    );
                }

                continue;
            };

            let mut patched = Patched {
                identifier: identifier.to_vec(),
                kind: kind.to_vec(),
                ..Patched::default()
            };

            if let Some(led_to) = state.patched.get_mut(&span.id).map(core::mem::take) {
                patched.take_over(led_to);
            }

            capture_originals(data, span, &mut patched, &properties);
            patched.checked = checked_in(data, span);

            if unsafe {
                super::format::wire_color_property(
                    bytes,
                    span,
                    properties.background,
                    &mut patched.background,
                )
            } != 0
                && patched.background != 0
            {
                collect_see_through(
                    bytes,
                    spans,
                    span.id,
                    patched.background,
                    1,
                    &mut patched.see_through,
                );
            }

            collect_owned_texts(&mut state.scaled, &state.text_sizes, bytes, spans, span.id);
            collect_labels(&mut state.labeled, bytes, spans, span.id);
            let wrappers = collect_wrappers(
                &mut state.known_wrappers,
                bytes,
                spans,
                span.id,
                &properties,
            );
            restore_orphans(state, &wrappers, out, changed, bytes, length);

            if !wrappers.is_empty() {
                state.wrappers.insert(span.id, wrappers);
            }

            let mut patch = AstralNodePatch::default();
            let result = call_patcher(prefix, span.id, &patched, &mut patch);

            if result < 0 {
                retry_later(state, span.id);
            }

            if result > 0 {
                if *changed == 0 {
                    out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
                }

                *changed = 1;
                write_patch(out, span.id, &mut patched, &patch);
                write_wrappers(out, state.wrappers.get_mut(&span.id), &patch);
                write_scaled(out, &mut state.scaled, span.id, &patch);
                write_labels(out, &mut state.labeled, span.id, &patch, true);
            }

            insert_patched(state, span.id, patched);
        }

        patch_late_layers(state, bytes, spans, out, changed, length);
        adopt_late_texts(state, bytes, spans, out, changed, length);
        learn_awaited_kinds(state, bytes, spans);
    });
}

pub fn refresh_all_node_patches() {
    with_state(|state| state.refresh_all = true);
}

pub fn astral_wire_request_node_patch_refresh() {
    refresh_all_node_patches();
}

/// Tells a refresh whose part of the screen an element is.
pub fn part_of(id: i32, identifier: &[u8]) -> super::refresh_scope::Part<'_> {
    let message = if identifier == b"message-row" {
        super::decorate::wire_row_message(id)
    } else {
        message_of_identifier(identifier)
    };

    super::refresh_scope::Part {
        identifier,
        message,
        user: 0,
    }
}

pub unsafe fn astral_wire_refresh_node_patches(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if PATCHER.get::<NodePatcher>().is_none() {
        return 0;
    }

    let mut out = Out::batch();
    let scope = super::refresh_scope::current();
    let any = with_state(|state| {
        let mut any = false;
        let prefixes = Arc::clone(&state.prefixes);
        let full = core::mem::take(&mut state.refresh_all);
        let retrying = core::mem::take(&mut state.busy_nodes);

        if !full && retrying.is_empty() && scope.is_none() {
            return false;
        }

        let mut busy = Vec::new();
        let wrappers = &mut state.wrappers;

        for (id, patched) in state.patched.iter_mut() {
            let wanted = full
                || retrying.contains(id)
                || scope.as_deref().is_some_and(|scope| {
                    patched
                        .names()
                        .any(|(identifier, _)| scope.touches(part_of(*id, identifier)))
                });

            if !wanted {
                continue;
            }

            let mut patch = AstralNodePatch::default();
            let prefix = key_offset(&prefixes, &patched.identifier).unwrap_or(0);

            if call_patcher(prefix, *id, patched, &mut patch) < 0 {
                busy.push(*id);
                continue;
            }

            let labels_changed = patched
                .written
                .as_ref()
                .is_none_or(|written| label_differs(written, &patch));
            let wrote = write_patch(&mut out, *id, patched, &patch)
                | write_wrappers(&mut out, wrappers.get_mut(id), &patch);
            let relabeled = write_labels(&mut out, &mut state.labeled, *id, &patch, labels_changed);
            let changed =
                write_scaled(&mut out, &mut state.scaled, *id, &patch) || wrote || relabeled;
            super::refresh_scope::asked(
                scope.as_deref(),
                part_of(*id, &patched.identifier),
                changed,
            );
            any |= changed;
        }

        if !busy.is_empty() {
            for id in busy {
                retry_later(state, id);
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
