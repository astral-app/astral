mod building;
mod cleanup;
mod colors;
mod gif_taps;
mod images;
mod writer;
mod writing;

use super::tag::{Op, Tag};
use astral_base::enums::{Align, Justify};
use core::ffi::{c_char, c_int};
use std::collections::{BTreeMap, VecDeque};

use super::fast_map::{HashMap, HashSet};
use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::abi::{AstralPatchTarget, Callback, current_channel, wire_message_author};

use super::children::{
    discord_children, discord_parent, node_record, wire_discord_children, wire_discord_parent,
};

use super::decorate::{
    TRACK_AVATAR_IMAGE, tracked_value, wire_allocate_node, wire_row_message, wire_write_host_layout,
};

use super::format::{
    Span, batch_of, child, find_flag, find_string, spans_of, type_is, wire_child_list,
    wire_creation, wire_parent_of,
};

use super::out::{AstralWireBuffer, Out, PropertyOut};

use super::patch::{
    c_strings, message_of_identifier, part_of, read_identifier, wire_mark_refresh_busy,
};

use super::prefixes::Prefixes;
use super::properties;
use super::relative::{self, Elements};

use building::evaluate;
use cleanup::{clear_abandoned, note_base, note_bases, remove_orphans};
pub use colors::*;
pub use gif_taps::*;
use images::{containing_sheet, follow_image, image_parent, insert_at_image, retarget};
use writer::{Writer, remember_state, resolve_paths};
pub use writing::*;

pub const INSERT_VIEW: c_int = 2;
pub const INSERT_TEXT: c_int = 1;
pub const INSERT_IMAGE: c_int = 3;
pub const INSERT_PLAYER: c_int = 4;
pub const INSERT_LOTTIE: c_int = 5;
pub const INSERT_HSCROLL: c_int = 6;
pub const INSERT_SLIDER: c_int = 7;
pub const INSERT_NATIVE: c_int = 8;
pub const INSERT_INPUT: c_int = 9;
const MAX_NATIVE_PROPS: usize = 64;
const MAX_NATIVE_BYTES: usize = 64 << 10;
pub const INSERT_CAPACITY: usize = 32;
pub const LEADING_OFFSET: c_int = 2;
pub const PROFILE_TAB_PAGE_CAPACITY: usize = 1024;

fn insert_capacity(identifier: &[u8]) -> usize {
    if identifier.starts_with(crate::profile_tabs::PAGE_PREFIX.as_bytes()) {
        PROFILE_TAB_PAGE_CAPACITY
    } else {
        INSERT_CAPACITY
    }
}

pub const INSERT_FOLLOW_TEXT: u32 = 1 << 21;
pub const INSERT_FOLLOW_SURFACE: u32 = 1 << 22;
pub const INSERT_FOLLOW_SURFACE_RADIUS: u32 = 1 << 23;
pub const INSERT_MOTION: u32 = 1 << 24;
const FOLLOWED: u32 = INSERT_FOLLOW_TEXT | INSERT_FOLLOW_SURFACE | INSERT_FOLLOW_SURFACE_RADIUS;

pub(crate) const COLOR: u32 = 1 << 0;
pub(crate) const BACKGROUND: u32 = 1 << 1;
pub(crate) const RADIUS: u32 = 1 << 2;
pub(crate) const PADDING: u32 = 1 << 3;
pub(crate) const MARGIN: u32 = 1 << 4;
pub(crate) const FONT_SIZE: u32 = 1 << 5;
pub(crate) const WIDTH: u32 = 1 << 6;
pub(crate) const HEIGHT: u32 = 1 << 7;
pub(crate) const ROW: u32 = 1 << 8;
pub(crate) const TINT: u32 = 1 << 9;
pub(crate) const BOLD: u32 = 1 << 10;
pub(crate) const JUSTIFY: u32 = 1 << 11;
pub(crate) const FILL: u32 = 1 << 12;
pub(crate) const MUTED: u32 = 1 << 13;
pub(crate) const FILL_HEIGHT: u32 = 1 << 14;
pub(crate) const ALIGN: u32 = 1 << 15;
pub(crate) const COVER: u32 = 1 << 16;
pub(crate) const FIXED: u32 = 1 << 17;
pub(crate) const PULSE: u32 = 1 << 18;
pub(crate) const ANIMATED: u32 = 1 << 19;
pub(crate) const ABSOLUTE: u32 = 1 << 20;

const IMAGE_SELECTOR: &[u8] = b"image:";
const PICKER_IMAGE_SELECTOR: &[u8] = b"picker-image:";
const PICKER_ANCESTORS: usize = 16;

const MAX_PREFIX_LENGTH: usize = 256;
/// Every row of a list an addon orders is drawn, and each is somewhere an addon may insert.
const TARGET_CAPACITY: usize = 2048;
const SEEN_CAPACITY: usize = 8192;
const TARGET_CHILDREN: usize = 48;
const MOST_OTHER_WAYS: usize = 8;
const PATH_SEPARATOR: u8 = 0x1f;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InsertMotion {
    pub opacity: f64,
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub duration_ms: f64,
    pub delay_ms: f64,
    pub spring: bool,
    pub looping: bool,
}

impl InsertMotion {
    pub const REST: InsertMotion = InsertMotion {
        opacity: 1.0,
        x: 0.0,
        y: 0.0,
        scale: 1.0,
        duration_ms: 300.0,
        delay_ms: 0.0,
        spring: false,
        looping: false,
    };
}

/// The properties a plugin gives one of Discord's own views.
pub struct NativeProps {
    text: String,
    fields: serde_json::Map<String, serde_json::Value>,
    dropped: Vec<String>,
}

impl NativeProps {
    pub fn new(props: serde_json::Value) -> Result<Self, String> {
        let text = props.to_string();

        let serde_json::Value::Object(mut fields) = props else {
            return Err("props must be a table with names".into());
        };

        if text.len() > MAX_NATIVE_BYTES {
            return Err(format!(
                "props are larger than {} KiB",
                MAX_NATIVE_BYTES >> 10
            ));
        }

        if fields.len() > MAX_NATIVE_PROPS {
            return Err(format!("more than {MAX_NATIVE_PROPS} props"));
        }

        let mut dropped = Vec::new();

        fields.retain(|name, value| {
            let is_encodable = encodable(value, 0);

            if !is_encodable {
                dropped.push(name.clone());
            }

            is_encodable
        });

        Ok(Self {
            text,
            fields,
            dropped,
        })
    }

    /// The names of properties with values Discord's views cannot take.
    pub fn dropped(&self) -> &[String] {
        &self.dropped
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_fields(self) -> serde_json::Map<String, serde_json::Value> {
        self.fields
    }
}

/// Room for a node's tap, hold and drag actions, and the id they come with.
const TAP_CAPACITY: usize = 192;

#[repr(C)]
#[derive(Clone)]
pub struct AstralInsertNode {
    pub kind: c_int,
    pub parent: c_int,
    pub fields: u32,
    pub text: [c_char; 640],
    pub uri: [c_char; 256],
    pub tap: [c_char; TAP_CAPACITY],
    pub color: u32,
    pub background: u32,
    pub radius: f64,
    pub font_size: f64,
    pub font_weight: f64,
    pub width: f64,
    pub height: f64,
    pub padding: [f32; 4],
    pub margin: [f32; 4],
    pub justify: Justify,
    pub align: Align,
    pub pulse_ms: f64,
    pub pulse_delay_ms: f64,
    pub motion: InsertMotion,
    pub value: f64,
    pub steps: i32,
    pub native_kind: [c_char; 32],
    pub native_props: Option<Arc<NativeProps>>,
    pub label: [c_char; 128],
    pub placeholder: [c_char; 128],
    pub owner: u32,
}

impl AstralInsertNode {
    pub fn empty() -> Self {
        AstralInsertNode {
            kind: 0,
            parent: 0,
            fields: 0,
            text: [0; 640],
            uri: [0; 256],
            tap: [0; TAP_CAPACITY],
            color: 0,
            background: 0,
            radius: 0.0,
            font_size: 0.0,
            font_weight: 0.0,
            width: 0.0,
            height: 0.0,
            padding: [0.0; 4],
            margin: [0.0; 4],
            justify: Justify::Start,
            align: Align::Start,
            pulse_ms: 0.0,
            pulse_delay_ms: 0.0,
            motion: InsertMotion::REST,
            value: 0.0,
            steps: 0,
            native_kind: [0; 32],
            native_props: None,
            label: [0; 128],
            placeholder: [0; 128],
            owner: 0,
        }
    }
}

fn text_of(field: &[c_char]) -> &[u8] {
    let length = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());

    unsafe { core::slice::from_raw_parts(field.as_ptr().cast::<u8>(), length) }
}

pub type NodeInserter =
    unsafe fn(*const AstralPatchTarget, *mut AstralInsertNode, usize, *mut c_int) -> c_int;

#[derive(Clone, Default)]
struct Target {
    style_source: i32,
    image: i32,
    identifier: Vec<u8>,
    parent: Vec<u8>,
    label: Vec<u8>,
    checked: Option<bool>,
    kind: Vec<u8>,
    children: Vec<i32>,
    inserted: Vec<i32>,
    players: Vec<i32>,
    top_level: usize,
    at_start: bool,
    leading: usize,
    user: u64,
    built: u64,
    seen: u64,
    left_behind: bool,
    /// The other names and ways addons have for this same element.
    other_ways: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Target {
    fn is_reached_by(&self, identifier: &[u8], kind: &[u8]) -> bool {
        (self.identifier == identifier && self.kind == kind)
            || self
                .other_ways
                .iter()
                .any(|(name, way)| name == identifier && way == kind)
    }
}

#[derive(Clone)]
struct PathBase {
    identifier: Vec<u8>,
    resolved: i32,
    searched: Vec<i32>,
    user: u64,
    /// Whether other paths may lead from here since it was last followed.
    has_new_paths: bool,
}

impl PathBase {
    /// A search that found nothing is worth repeating only once something it passed has changed.
    fn may_resolve(&self, relisted: &HashSet<i32>) -> bool {
        self.searched.is_empty() || self.searched.iter().any(|node| relisted.contains(node))
    }
}

#[derive(Default)]
struct State {
    prefixes: Arc<InsertPrefixes>,
    targets: HashMap<i32, Target>,
    /// By their node, so that those drawn first go first.
    bases: BTreeMap<i32, PathBase>,
    clock: u64,
    seen: HashMap<i32, Vec<u8>>,
    orphans: Vec<i32>,
    orphaned_players: Vec<i32>,
    abandoned: Vec<(i32, Target)>,
}

impl State {
    fn has_room_for(&mut self, id: i32) -> bool {
        if self.targets.contains_key(&id) || self.targets.len() < TARGET_CAPACITY {
            return true;
        }

        let Some(oldest) = self
            .targets
            .iter()
            .min_by_key(|(_, target)| (!target.inserted.is_empty(), target.seen))
            .map(|(id, _)| *id)
        else {
            return false;
        };

        self.abandon(oldest);

        true
    }

    /// Stops following a part that stays on screen, so what was drawn into it has to go.
    fn abandon(&mut self, id: i32) {
        if let Some(target) = self.targets.remove(&id)
            && !target.inserted.is_empty()
        {
            self.abandoned.push((id, target));
        }

        unpublish(id);
    }

    fn discard(&mut self, id: i32) {
        if let Some(target) = self.targets.remove(&id) {
            if !target.players.is_empty() {
                self.orphans.extend(target.inserted.iter().copied());
                self.orphaned_players.extend(target.players);
            }

            for inserted in &target.inserted {
                super::tween::wire_tween_forget(*inserted);
            }
        }

        unpublish(id);
    }

    fn note_seen(&mut self, bytes: *const u8, spans: &[Span]) {
        for removed in super::children::removed_descendants().iter() {
            self.seen.remove(removed);
        }

        for span in spans {
            let data = batch_of(bytes, span);

            match Op::parse(span.op) {
                Some(Op::Remove) => {
                    for position in 0..span.child_count {
                        self.seen.remove(&child(data, span, position));
                    }
                }
                Some(Op::Create | Op::Update) => {
                    let Some(identifier) = super::identifiers::accessibility_id(data, span) else {
                        continue;
                    };

                    if self.seen.len() >= SEEN_CAPACITY && !self.seen.contains_key(&span.id) {
                        self.seen.clear();
                    }

                    self.seen.insert(span.id, identifier.to_vec());
                }
                _ => {}
            }
        }
    }

    fn adopt_seen(&mut self) {
        let based: Vec<(i32, Vec<u8>)> = self
            .seen
            .iter()
            .filter(|(_, identifier)| self.prefixes.lead_from(identifier))
            .map(|(id, identifier)| (*id, identifier.clone()))
            .collect();

        for (id, identifier) in based {
            note_base(self, id, &identifier, 0);
        }

        let matching: Vec<(i32, Vec<u8>)> = self
            .seen
            .iter()
            .filter(|(id, identifier)| {
                self.prefixes.length_in(identifier) > 0 && !self.targets.contains_key(id)
            })
            .map(|(id, identifier)| (*id, identifier.clone()))
            .collect();

        for (id, identifier) in matching {
            if !self.has_room_for(id) {
                break;
            }

            let target = Target {
                identifier,
                children: known_children(id)
                    .into_iter()
                    .take(TARGET_CHILDREN)
                    .collect(),
                ..Target::default()
            };

            self.track(id, target);
        }
    }

    fn track(&mut self, id: i32, mut target: Target) {
        self.clock += 1;
        target.seen = self.clock;
        self.targets.insert(id, target);
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
type Published = HashMap<i32, (Vec<i32>, bool, usize)>;

static PUBLISHED: Mutex<Option<Published>> = Mutex::new(None);

fn publish(id: i32, target: &Target) {
    if let Ok(mut published) = PUBLISHED.lock() {
        published.get_or_insert_with(HashMap::default).insert(
            id,
            (
                target.inserted[..target.top_level].to_vec(),
                target.at_start,
                leading(target),
            ),
        );
    }
}

fn unpublish(id: i32) {
    if let Ok(mut published) = PUBLISHED.lock()
        && let Some(published) = published.as_mut()
    {
        published.remove(&id);
    }
}

static INSERTER: Callback = Callback::new();

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    let mut state = STATE.lock().ok()?;

    Some(work(state.get_or_insert_with(State::default)))
}

pub fn astral_wire_set_node_inserter(inserter: Option<NodeInserter>) {
    INSERTER.set(inserter);
}

pub unsafe fn astral_wire_set_insert_prefixes(prefixes: *const *const c_char, count: usize) {
    let prefixes = unsafe { c_strings(prefixes, count, MAX_PREFIX_LENGTH) };
    with_state(|state| {
        state.prefixes = Arc::new(InsertPrefixes::new(&prefixes));

        for base in state.bases.values_mut() {
            base.has_new_paths = true;
        }

        state.adopt_seen();
    });
}

/// Where the addons insert, sorted by how an element is found.
#[derive(Default)]
struct InsertPrefixes {
    all: Prefixes,
    paths: Vec<Vec<u8>>,
    images: Prefixes,
    picker_images: Prefixes,
}

impl InsertPrefixes {
    fn new(prefixes: &[Vec<u8>]) -> Self {
        let named_in = |namespace: &[u8]| {
            prefixes
                .iter()
                .filter_map(|prefix| prefix.strip_prefix(namespace))
                .filter(|selector| !selector.is_empty())
                .collect()
        };

        Self {
            all: prefixes.iter().map(Vec::as_slice).collect(),
            paths: prefixes
                .iter()
                .filter(|prefix| split_path(prefix).is_some() || relative::may_end_in_steps(prefix))
                .cloned()
                .collect(),
            images: named_in(IMAGE_SELECTOR),
            picker_images: named_in(PICKER_IMAGE_SELECTOR),
        }
    }

    fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    fn length_in(&self, identifier: &[u8]) -> usize {
        self.all.first_length(identifier).unwrap_or(0)
    }

    fn lead_from(&self, identifier: &[u8]) -> bool {
        self.paths
            .iter()
            .any(|prefix| path_steps(prefix, identifier).is_some())
    }

    fn follow_images(&self) -> bool {
        !self.images.is_empty() || !self.picker_images.is_empty()
    }
}

static PROFILE_USER: AtomicU64 = AtomicU64::new(0);
static OWN_USER: AtomicU64 = AtomicU64::new(0);

pub fn profile_user_of(method: &str, path: &str) -> Option<u64> {
    if method != "GET" {
        return None;
    }

    let route = path.split('?').next()?.strip_prefix("/api/v")?;
    let (version, rest) = route.split_once('/')?;

    if version.is_empty() || !version.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    let user = rest.strip_prefix("users/")?.strip_suffix("/profile")?;

    if user.is_empty() || !user.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    user.parse().ok()
}

pub fn profile_user() -> u64 {
    PROFILE_USER.load(Ordering::Relaxed)
}

pub fn own_user() -> u64 {
    OWN_USER.load(Ordering::Relaxed)
}

pub fn set_own_user(user: u64) {
    OWN_USER.store(user, Ordering::Relaxed);
}

pub(crate) fn adopt_page(
    out: &mut Out,
    id: i32,
    identifier: &[u8],
    user: u64,
    style_source: i32,
) -> bool {
    with_state(|state| {
        if state.prefixes.is_empty() || !state.has_room_for(id) {
            return false;
        }

        let prefixes = Arc::clone(&state.prefixes);

        let mut target = Target {
            style_source,
            identifier: identifier.to_vec(),
            kind: b"view".to_vec(),
            user,
            ..Target::default()
        };

        let built = evaluate(out, &prefixes, id, &mut target, false);
        state.track(id, target);
        built
    })
    .unwrap_or(false)
}

pub fn note_profile_request(method: &str, path: &str) {
    if let Some(user) = profile_user_of(method, path) {
        PROFILE_USER.store(user, Ordering::Relaxed);
    }
}

fn batch_avatar_user(spans: &[Span]) -> u64 {
    spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .find_map(|span| tracked_value(span.id, TRACK_AVATAR_IMAGE).filter(|user| *user != 0))
        .unwrap_or_else(|| PROFILE_USER.load(Ordering::Relaxed))
}

fn remember_children(target: &mut Target, children: impl Iterator<Item = i32>) {
    let inserted = target.inserted.clone();
    target.children = children
        .filter(|id| !inserted.contains(id))
        .take(TARGET_CHILDREN)
        .collect();
}

pub(super) fn list_children(bytes: *const u8, spans: &[Span], id: i32) -> Option<Vec<i32>> {
    let list = unsafe { wire_child_list(bytes, spans.as_ptr(), spans.len(), id).as_ref() }?;
    let data = batch_of(bytes, list);

    Some(
        (0..list.child_count)
            .map(|position| child(data, list, position))
            .collect(),
    )
}

pub(super) fn known_children(id: i32) -> Vec<i32> {
    let mut known: *const i32 = core::ptr::null();
    let count = unsafe { wire_discord_children(id, &mut known) };

    if known.is_null() || count == 0 {
        Vec::new()
    } else {
        unsafe { core::slice::from_raw_parts(known, count as usize) }.to_vec()
    }
}

fn stop_players(out: &mut Out, players: &mut Vec<i32>) {
    let playing = properties::current().playing;

    for player in players.drain(..) {
        out.update(player, 1);
        out.prop_bool(playing, false);
    }
}

fn remove_inserted(out: &mut Out, target: &mut Target) {
    stop_players(out, &mut target.players);

    if target.inserted.is_empty() {
        return;
    }

    out.put_op(Op::Remove);
    out.put32(target.inserted.len() as u32);

    for id in &target.inserted {
        out.put(&id.to_le_bytes());
        super::tween::wire_tween_forget(*id);
    }

    target.inserted.clear();
    target.top_level = 0;
}

pub unsafe fn wire_inserted_children(
    parent: i32,
    children: *mut i32,
    capacity: u32,
    at_start: *mut c_int,
) -> u32 {
    let Ok(published) = PUBLISHED.lock() else {
        return 0;
    };

    let Some((top, start, _)) = published
        .as_ref()
        .and_then(|published| published.get(&parent))
    else {
        return 0;
    };

    let count = top.len().min(capacity as usize);

    if !children.is_null() {
        unsafe { core::ptr::copy_nonoverlapping(top.as_ptr(), children, count) };
    }

    if !at_start.is_null() {
        unsafe { *at_start = c_int::from(*start) };
    }

    count as u32
}

/// How many of the inserted nodes go before the children Discord gave the node.
fn leading(target: &Target) -> usize {
    if target.at_start {
        target.top_level
    } else {
        target.leading.min(target.top_level)
    }
}

/// Puts the nodes inserted into `parent` around its other children.
pub(super) fn around(parent: i32, children: Vec<i32>) -> Vec<i32> {
    let published = PUBLISHED.lock().unwrap_or_else(PoisonError::into_inner);

    match published
        .as_ref()
        .and_then(|published| published.get(&parent))
    {
        Some((top, _, leading)) => [&top[..*leading], &children, &top[*leading..]].concat(),
        None => children,
    }
}

fn put_target_children(out: &mut Out, id: i32, target: &Target) {
    publish(id, target);

    if unsafe { wire_write_host_layout(out, id) } != 0 {
        return;
    }

    let rows = super::row_order::in_order(id, &target.children);
    put_children(out, id, &around(id, rows));
}

fn valid_steps(steps: &[u8]) -> bool {
    !steps.is_empty()
        && (steps.iter().all(|step| relative::is_step(*step)) || relative::is_relative(steps))
}

fn split_path(prefix: &[u8]) -> Option<(&[u8], &[u8])> {
    let separator = prefix.iter().position(|byte| *byte == PATH_SEPARATOR)?;

    Some((&prefix[..separator], &prefix[separator + 1..]))
}

fn path_steps<'a>(prefix: &'a [u8], identifier: &[u8]) -> Option<&'a [u8]> {
    if let Some((head, steps)) = split_path(prefix) {
        return (identifier.starts_with(head) && valid_steps(steps)).then_some(steps);
    }

    let steps = prefix.strip_prefix(identifier)?;

    valid_steps(steps).then_some(steps)
}

/// Where the steps lead from an element that is on screen, or 0.
pub fn resolved_from(node: i32, steps: &[u8]) -> i32 {
    follow_path(core::ptr::null(), &[], node, steps, &mut Vec::new())
}

pub(super) fn follow_path(
    bytes: *const u8,
    spans: &[Span],
    node: i32,
    steps: &[u8],
    searched: &mut Vec<i32>,
) -> i32 {
    let elements = Elements { bytes, spans };

    if relative::is_relative(steps) {
        relative::find(elements, node, steps, searched)
    } else {
        elements.follow(node, steps)
    }
}

pub unsafe fn wire_insert_nodes(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let spans = spans_of(pointer, count);
    let composer_changed = super::composer::take_controls_changed();
    with_state(|state| state.note_seen(bytes, spans));
    forget_gif_taps(bytes, spans);

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let mut writer = Writer {
        out,
        changed,
        original: unsafe { core::slice::from_raw_parts(bytes, length) },
    };

    with_state(|state| {
        for span in spans
            .iter()
            .filter(|span| span.op == Op::Create || span.op == Op::SetChildren)
        {
            remember_gif_tap(state, bytes, spans, span, &mut writer);
        }

        if state.prefixes.is_empty() || INSERTER.get::<NodeInserter>().is_none() {
            return;
        }

        let prefixes = Arc::clone(&state.prefixes);
        let follows_images = prefixes.follow_images();

        for span in spans {
            let data = batch_of(bytes, span);

            match Op::parse(span.op) {
                Some(Op::Remove) => {
                    for position in 0..span.child_count {
                        let removed = child(data, span, position);
                        state.discard(removed);
                    }
                }
                Some(Op::SetChildren) => {
                    let created =
                        !unsafe { wire_creation(spans.as_ptr(), spans.len(), span.id) }.is_null();

                    let Some(target) = state.targets.get_mut(&span.id).filter(|_| !created) else {
                        continue;
                    };

                    remember_children(
                        target,
                        (0..span.child_count).map(|position| child(data, span, position)),
                    );

                    if target.top_level == 0 {
                        continue;
                    }

                    if *writer.changed == 0 {
                        writer.out.put(writer.original);
                    }

                    *writer.changed = 1;
                    put_target_children(writer.out, span.id, target);
                }
                Some(Op::Create) => {
                    let Some((identifier, kind)) = read_identifier(data, span) else {
                        insert_at_image(state, bytes, spans, span, &mut writer);
                        continue;
                    };

                    if prefixes.length_in(identifier) == 0 {
                        continue;
                    }

                    if !state.has_room_for(span.id) {
                        continue;
                    }

                    let mut target = state.targets.remove(&span.id).unwrap_or_default();
                    target.identifier = identifier.to_vec();
                    target.kind = kind.to_vec();
                    remember_state(&mut target, data, span);

                    if let Some(children) = list_children(bytes, spans, span.id) {
                        remember_children(&mut target, children.into_iter());
                    }

                    let mut staged = Out::default();

                    if evaluate(&mut staged, &prefixes, span.id, &mut target, false) {
                        writer.append(&staged);
                    }

                    staged.discard();
                    state.track(span.id, target);
                }
                Some(Op::Update) => {
                    if follows_images {
                        follow_image(state, &prefixes, data, span, &mut writer);
                    }

                    retarget(state, &prefixes, data, span, &mut writer);
                }
                _ => {}
            }
        }

        note_bases(state, bytes, spans);
        remove_orphans(state, &mut writer);
        resolve_paths(state, bytes, spans, &mut writer);
        clear_abandoned(state, bytes, spans, &mut writer);

        if composer_changed {
            let mut staged = Out::default();

            for (id, target) in &mut state.targets {
                if target.identifier.starts_with(b"composer")
                    && evaluate(&mut staged, &prefixes, *id, target, true)
                {
                    writer.append(&staged);
                    staged.discard();
                    staged = Out::default();
                }
            }

            staged.discard();
        }
    });
}

pub unsafe fn astral_wire_refresh_node_inserts(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if INSERTER.get::<NodeInserter>().is_none() {
        return 0;
    }

    let mut out = Out::batch();
    let scope = super::refresh_scope::current();
    let any = with_state(|state| {
        let prefixes = Arc::clone(&state.prefixes);
        let mut any = false;

        for (id, target) in state.targets.iter_mut() {
            let part = super::refresh_scope::Part {
                user: target.user,
                ..part_of(*id, &target.identifier)
            };

            let covered = super::refresh_scope::covers(scope.as_deref(), part)
                || target.other_ways.iter().any(|(identifier, _)| {
                    super::refresh_scope::covers(scope.as_deref(), part_of(*id, identifier))
                });

            if !covered {
                continue;
            }

            let changed = evaluate(&mut out, &prefixes, *id, target, true);

            let part = super::refresh_scope::Part {
                user: target.user,
                ..part_of(*id, &target.identifier)
            };

            super::refresh_scope::asked(scope.as_deref(), part, changed);
            any |= changed;
        }

        let mut changed = 0;

        let mut writer = Writer {
            out: &mut out,
            changed: &mut changed,
            original: &[],
        };

        resolve_paths(state, core::ptr::null(), &[], &mut writer);
        clear_abandoned(state, core::ptr::null(), &[], &mut writer);
        remove_orphans(state, &mut writer);
        any || changed != 0
    })
    .unwrap_or(false);

    if !any {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}

#[cfg(test)]
mod gif_tap_tests;

#[cfg(test)]
mod follow_text_tests;

#[cfg(test)]
mod node_tests;
