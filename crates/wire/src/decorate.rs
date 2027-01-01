mod authors;
mod backgrounds;
mod badges;
mod blocks;
mod corners;
mod forwarded;
mod headers;
mod media;
mod quotes;
mod replies;
mod rows;
mod stickers;
mod surface;
mod tags;
mod times;

use super::fast_map::{HashMap, HashSet};
use super::tag::{Op, Tag};
use astral_base::enums::{BubbleGrouping, ReplyPlacement, TimePlacement};
use astral_base::os::OsStrExt;
use core::ffi::{c_char, c_int};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::abi::{Callback, Tracked};
use super::children::discord_children;
use super::cursor::Cursor;

use super::format::{
    Span, child, find_string, property_cursor, spans_of, type_is, wire_child_list, wire_creation,
};

use super::ids::{avatar_user, current_channel, parse_id, prefixed, wire_set_current_channel};
use super::insert::{INSERT_CAPACITY, wire_inserted_children};
use super::message_text::wire_apply_message_text;
use super::out::{AstralWireBuffer, Out, PropertyOut};

use super::patch::{
    message_of_identifier, read_identifier, wire_mark_refresh_busy, wire_patching_active,
};

use super::properties;

pub use authors::*;
pub use backgrounds::*;
use badges::{absorb_badge, observe_badge, with_badges};

use blocks::{
    add_block, background_style, bubble_late_blocks, find_block, forget_untagged_blocks,
    has_ancestor, has_block_content, mark_sticker_block, prune_detached_blocks,
    refilled_text_blocks, release_reused_blocks, remember_block, remember_block_children,
    replace_text_block, text_block,
};

use corners::{
    grouped_corners, media_block_radius, shown_corners, wanted_inner_padding, write_corners,
    write_media_corners,
};

use forwarded::{
    drop_forwarded_parts, is_content_block, lift_forwarded_blocks, remembered_forwarded,
};

use headers::{
    content_message, header_is_current, listed_header, release_moved_header, remember_avatar,
    remember_header, remember_known_header, write_avatar_shift, write_header_layout,
};

use media::{
    card_width, create_media_host, detach_media_host, embedded_media_blocks, full_width_media,
    has_property, is_media_block, remove_media_host, wants_media_host, write_card_sizes,
    write_media_sizes,
};

pub use quotes::*;
use replies::{remember_recycled_reply, remember_reply, write_reply_style};
pub use rows::*;
use stickers::{is_sticker_node, sticker_bubble_block};

use surface::{
    bubble_padding, mergeable, valid_style, write_background_update, write_bubble_update,
    write_inner_padding, write_preview_style, write_surface,
};

pub use tags::*;
pub use times::*;

pub const TRACK_NONE: u8 = 0;
pub const TRACK_AUTHOR: u8 = 1;
pub const TRACK_AVATAR: u8 = 2;
pub const TRACK_AVATAR_IMAGE: u8 = 3;
pub const TRACK_CHANNEL: u8 = 4;
pub const TRACK_TIMESTAMP: u8 = 5;

const TRACK_CAPACITY: usize = 32768;
pub const MAX_TAGS: usize = 8;
const MAX_DECORATED: usize = 4096;
const MAX_TAGGED_CHILDREN: usize = 64;
pub const FIRST_TAG_ID: i32 = 0x7b00_0000;
const TAG_ID_RANGE: i32 = 0x00f0_0000;

const MEDIA_CAPACITY: usize = 512;
const BUBBLE_CHILDREN: usize = 4;
const EMBEDDED_MEDIA_DEPTH: usize = 12;

const CONTENT_PREFIX: &[u8] = b"message.content:";
const TIMELINE_PREFIX: &[u8] = b"chat.timeline:";
const FORWARDED_MESSAGE: &[u8] = b"forwarded-message";
const BUBBLE_PADDING: [f32; 4] = [14.0, 10.0, 14.0, 10.0];
const MEDIA_BLOCK_PADDING: [f32; 4] = [0.0, 8.0, 0.0, 0.0];
const MEDIA_SIZE_NODES: usize = 32;
const MEDIA_INSET: f32 = 8.0;
const NO_PADDING: [f32; 4] = [0.0; 4];
const CORNER_TOP_LEFT: i32 = 1;
const CORNER_TOP_RIGHT: i32 = 2;
const CORNER_BOTTOM_RIGHT: i32 = 8;
const CORNERS_ALL: i32 = 15;
const GROUP_GAP: f32 = 4.0;

pub(crate) const TAG_ORIGINAL_POSTER: c_int = 1;
pub(crate) const TAG_ICON: c_int = 2;
pub(crate) const TAG_TEXT: c_int = 3;
pub(crate) const TAG_BARS: c_int = 4;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AstralTag {
    pub text: [c_char; 32],
    pub action_id: [c_char; 96],
    pub background: u32,
    pub foreground: u32,
    pub gradient: [u32; 3],
    pub gradient_count: u32,
    pub shape: c_int,
    pub icon: [c_char; 512],
    pub tint: u32,
    pub sheen: u32,
    pub joins_badge: u32,
    pub trailing: u32,
    pub leading: u32,
    pub owner: u32,
}

impl AstralTag {
    pub const fn zeroed() -> Self {
        AstralTag {
            text: [0; 32],
            action_id: [0; 96],
            background: 0,
            foreground: 0,
            gradient: [0; 3],
            gradient_count: 0,
            shape: 0,
            icon: [0; 512],
            tint: 0,
            sheen: 0,
            joins_badge: 0,
            trailing: 0,
            leading: 0,
            owner: 0,
        }
    }
}

#[repr(C)]
pub struct Decorated {
    pub parent: i32,
    pub tags: [i32; MAX_TAGS * 4],
    pub count: u32,
    pub roots: [i32; MAX_TAGS],
    pub root_count: u32,
    pub message: u64,
    pub signature: u64,
}

#[repr(C)]
pub struct AstralDecorationContext {
    pub prefix: *const c_char,
    pub message_id: u64,
    pub user_id: u64,
    pub channel_id: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AstralWireStats {
    pub authors: u64,
    pub with_user: u64,
    pub with_channel: u64,
    pub tagged: u64,
    pub tracked_nodes: usize,
    pub decorated_rows: usize,
}

#[repr(C)]
pub struct AstralMessageBackgroundContext {
    pub message_id: u64,
    pub user_id: u64,
    pub channel_id: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AstralMessageBackgroundStyle {
    pub color: u32,
    pub radius: f64,
    pub bubble: c_int,
    pub reply: ReplyPlacement,
    pub name_inside: c_int,
    pub time: TimePlacement,
    pub padding_x: f64,
    pub padding_y: f64,
    pub grouping: BubbleGrouping,
    pub surface: BubbleSurface,
}

pub const MEDIA_CORNERS_UNCHANGED: c_int = 0;
pub const MEDIA_CORNERS_CONCENTRIC: c_int = 1;
pub const MEDIA_CORNERS_FLUSH: c_int = 2;
pub const MEDIA_CORNERS_REROUND: c_int = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleSurface {
    pub blur: f64,
    pub circular: c_int,
    pub media_corners: c_int,
    pub round_outer: c_int,
    pub group_spacing: f64,
    pub group_gap: f64,
    pub roomy: c_int,
    pub border_color: u32,
    pub border_width: f64,
}

impl Default for BubbleSurface {
    fn default() -> Self {
        Self {
            blur: 0.0,
            circular: 0,
            media_corners: MEDIA_CORNERS_UNCHANGED,
            round_outer: 0,
            group_spacing: -1.0,
            group_gap: -1.0,
            roomy: 0,
            border_color: 0,
            border_width: 0.0,
        }
    }
}

pub type AstralDecorator =
    unsafe fn(*const AstralDecorationContext, *mut AstralTag, usize) -> usize;

pub type AstralMessageBackgroundDecorator =
    unsafe fn(*const AstralMessageBackgroundContext, *mut AstralMessageBackgroundStyle) -> c_int;

static DECORATOR: Callback = Callback::new();
static BACKGROUND_DECORATOR: Callback = Callback::new();
static TRACKING: AtomicBool = AtomicBool::new(false);
static NEXT_TAG_ID: AtomicI32 = AtomicI32::new(FIRST_TAG_ID);

static STAT_AUTHORS: AtomicU64 = AtomicU64::new(0);
static STAT_WITH_USER: AtomicU64 = AtomicU64::new(0);
static STAT_WITH_CHANNEL: AtomicU64 = AtomicU64::new(0);
static STAT_TAGGED: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct Tags {
    nodes: Vec<i32>,
    roots: Vec<i32>,
    trailing: Vec<i32>,
    leading: Vec<i32>,
    absorbed: i32,
    message: u64,
    signature: u64,
}

#[derive(Clone, Default)]
struct Block {
    id: i32,
    parent: i32,
    media: bool,
    card: i32,
    card_color: u32,
    card_radius: f64,
    accent: i32,
    accent_color: u32,
    padding: [f32; 4],
    margin: [f32; 4],
    children: Vec<i32>,
    wide: bool,
    has_content: bool,
    sticker: bool,
    media_node: bool,
    sized: Vec<SizedNode>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SizedNode {
    id: i32,
    width: f64,
    height: Option<f64>,
    radius: Option<f64>,
}

#[derive(Default)]
struct Row {
    id: i32,
    message: u64,
    user: u64,
    channel: u64,
    original_color: u32,
    applied_color: u32,
    original_radius: f64,
    applied_radius: f64,
    applied_padding: [f32; 4],
    has_original: bool,
    active: bool,
    bubble: bool,
    reply_shown: ReplyPlacement,
    column: i32,
    reply: i32,
    reply_bar: i32,
    bar_children: Vec<i32>,
    bar_padding: [f32; 4],
    bar_margin: [f32; 4],
    reply_width_fill: bool,
    quoted_in: i32,
    quote_box: i32,
    media_host: i32,
    header: i32,
    timestamp: i32,
    time_parent: i32,
    time_parent_children: Vec<i32>,
    time_text: Vec<u8>,
    known_time: (i32, Vec<u8>),
    column_children: Vec<i32>,
    name_shown: bool,
    avatar: i32,
    avatar_margin: [f32; 4],
    avatar_shifted: bool,
    corners: i32,
    grouping: BubbleGrouping,
    group_start: bool,
    group_end: bool,
    inner: i32,
    inner_padding: [f32; 4],
    inner_applied: Option<[f32; 4]>,
    merged: bool,
    column_flex: Option<f64>,
    column_fill: Option<bool>,
    time_shown: TimePlacement,
    blocks: Vec<Block>,
    shown_blocks: usize,
    surface: BubbleSurface,
}

#[derive(Default)]
struct Backgrounds {
    rows: HashMap<i32, Row>,
    inside: Vec<i32>,
}

struct LateBlocks<'a> {
    contents: &'a [i32],
    media: &'a [i32],
    stickers: &'a [i32],
}

#[derive(Clone, Copy)]
enum LateBlockKind {
    Content,
    Media,
    Sticker,
}

#[derive(Clone, Copy, Default)]
struct ListedRow {
    id: i32,
    message: u64,
    user: u64,
    content: i32,
}

type Icons = Vec<(Vec<u8>, Vec<u8>)>;
type InlineTimes = HashMap<u64, (i32, Vec<u8>)>;

static TRACKED: Mutex<Option<HashMap<i32, Tracked>>> = Mutex::new(None);
static DECORATED: Mutex<Option<HashMap<i32, Tags>>> = Mutex::new(None);
static BACKGROUNDS: Mutex<Option<Backgrounds>> = Mutex::new(None);
static INLINE_TIMES: Mutex<Option<InlineTimes>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn with_tracked<T>(work: impl FnOnce(&mut HashMap<i32, Tracked>) -> T) -> T {
    let mut guard = lock(&TRACKED);
    work(guard.get_or_insert_with(HashMap::default))
}

fn with_decorated<T>(work: impl FnOnce(&mut HashMap<i32, Tags>) -> T) -> T {
    let mut guard = lock(&DECORATED);
    work(guard.get_or_insert_with(HashMap::default))
}

fn with_backgrounds<T>(work: impl FnOnce(&mut Backgrounds) -> T) -> T {
    let mut guard = lock(&BACKGROUNDS);
    work(guard.get_or_insert_with(Backgrounds::default))
}

fn with_inline_times<T>(work: impl FnOnce(&mut InlineTimes) -> T) -> T {
    let mut guard = lock(&INLINE_TIMES);
    work(guard.get_or_insert_with(HashMap::default))
}

pub fn tracked(id: i32) -> Option<Tracked> {
    with_tracked(|tracked| tracked.get(&id).copied()).filter(|slot| slot.kind != TRACK_NONE)
}

pub fn tracked_value(id: i32, kind: u8) -> Option<u64> {
    tracked(id)
        .filter(|slot| slot.kind == kind)
        .map(|slot| slot.value)
}

fn track(tracked: &mut HashMap<i32, Tracked>, id: i32, kind: u8, value: u64) {
    if tracked.len() < TRACK_CAPACITY || tracked.contains_key(&id) {
        tracked.insert(id, Tracked { id, kind, value });
    }
}

fn kind_of(tracked: &HashMap<i32, Tracked>, id: i32) -> u8 {
    tracked.get(&id).map_or(TRACK_NONE, |slot| slot.kind)
}

pub fn astral_wire_set_decorator(decorator: Option<AstralDecorator>) {
    DECORATOR.set(decorator);
}

pub fn astral_wire_set_message_background_decorator(
    decorator: Option<AstralMessageBackgroundDecorator>,
) {
    BACKGROUND_DECORATOR.set(decorator);
}

pub fn set_tracking(enabled: bool) {
    TRACKING.store(enabled, Ordering::Release);
}

pub fn astral_wire_stats() -> AstralWireStats {
    AstralWireStats {
        authors: STAT_AUTHORS.load(Ordering::Relaxed),
        with_user: STAT_WITH_USER.load(Ordering::Relaxed),
        with_channel: STAT_WITH_CHANNEL.load(Ordering::Relaxed),
        tagged: STAT_TAGGED.load(Ordering::Relaxed),
        tracked_nodes: with_tracked(|tracked| tracked.len()),
        decorated_rows: with_decorated(|decorated| decorated.len()),
    }
}

fn tag_id() -> i32 {
    NEXT_TAG_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            Some(if id + 1 >= FIRST_TAG_ID + TAG_ID_RANGE {
                FIRST_TAG_ID
            } else {
                id + 1
            })
        })
        .unwrap_or(FIRST_TAG_ID)
}

pub fn wire_allocate_node() -> i32 {
    tag_id()
}

pub fn wire_row_message(row: i32) -> u64 {
    with_backgrounds(|backgrounds| {
        backgrounds
            .rows
            .get(&row)
            .filter(|state| state.has_original)
            .map_or(0, |state| state.message)
    })
}

fn field(text: &[c_char]) -> &[u8] {
    let length = text
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(text.len());
    unsafe { core::slice::from_raw_parts(text.as_ptr().cast::<u8>(), length) }
}

fn put_original_once(out: &mut Out, original: &[u8], changed: &mut c_int) {
    if *changed == 0 {
        out.put(original);
    }

    *changed = 1;
}

struct Batch<'a> {
    bytes: &'a [u8],
    spans: &'a [Span],
}

impl<'a> Batch<'a> {
    fn creation(&self, id: i32) -> Option<&'a Span> {
        unsafe { wire_creation(self.spans.as_ptr(), self.spans.len(), id).as_ref() }
    }

    fn list(&self, id: i32) -> Option<&'a Span> {
        unsafe {
            wire_child_list(
                self.bytes.as_ptr(),
                self.spans.as_ptr(),
                self.spans.len(),
                id,
            )
            .as_ref()
        }
    }

    fn child(&self, span: &Span, position: u32) -> i32 {
        child(self.bytes, span, position)
    }

    fn children(&self, span: &Span, limit: usize) -> Vec<i32> {
        (0..span.child_count)
            .take(limit)
            .map(|position| self.child(span, position))
            .collect()
    }

    fn child_of(&self, parent: i32, position: u32) -> i32 {
        self.list(parent)
            .filter(|list| position < list.child_count)
            .map_or(0, |list| self.child(list, position))
    }

    fn was_removed(&self, id: i32) -> bool {
        self.spans
            .iter()
            .filter(|span| span.op == Op::Remove)
            .any(|span| (0..span.child_count).any(|position| self.child(span, position) == id))
    }
}

fn property_value<'a>(
    bytes: &'a [u8],
    span: &Span,
    wanted: u16,
    accepts: impl Fn(u8) -> bool,
) -> Option<Cursor<'a>> {
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property == wanted && accepts(tag) {
            return Some(cursor);
        }

        cursor.skip_value(tag, 0);
    }

    None
}

pub(crate) fn number_property(bytes: &[u8], span: &Span, wanted: u16) -> Option<f64> {
    let mut cursor = property_value(bytes, span, wanted, |tag| tag == Tag::Double)?;
    Some(f64::from_le_bytes(cursor.take(8)?.try_into().ok()?))
}

fn quad_property(bytes: &[u8], span: &Span, wanted: u16) -> Option<[f32; 4]> {
    let mut cursor = property_value(bytes, span, wanted, |tag| tag == Tag::Quad)?;
    let data = cursor.take(16)?;
    let mut quad = [0.0; 4];
    let (chunks, _) = data.as_chunks::<4>();

    for (value, chunk) in quad.iter_mut().zip(chunks) {
        *value = f32::from_le_bytes(*chunk);
    }

    Some(quad)
}

fn color_property(bytes: &[u8], span: &Span, wanted: u16) -> Option<u32> {
    let mut cursor = property_value(bytes, span, wanted, |tag| {
        tag == Tag::Int || tag == Tag::Long
    })?;
    let value = cursor.read32();
    (!cursor.failed()).then_some(value)
}

fn string_is(bytes: &[u8], span: &Span, wanted: u16, value: &[u8]) -> bool {
    find_string(bytes, span, wanted) == Some(value)
}

fn observe_properties(bytes: &[u8], span: &Span) {
    let properties = properties::current();
    let (mut cursor, count) = property_cursor(bytes, span);
    let mut selected = None;

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if tag == Tag::Null && property == properties.accessibility_id && span.op == Op::Update {
            with_tracked(|tracked| tracked.remove(&span.id));
            continue;
        }

        if tag == Tag::String
            && (property == properties.accessibility_id || property == properties.uri)
        {
            let length = cursor.read32() as usize;

            let Some(text) = cursor.take(length) else {
                return;
            };

            if property == properties.accessibility_id
                && let Some((guild, channel)) = timeline_place(text)
            {
                note_chat(span.id, guild, channel);
            }

            if let Some((kind, value)) =
                observed_kind(property == properties.accessibility_id, text)
            {
                with_tracked(|tracked| track(tracked, span.id, kind, value));

                if kind == TRACK_TIMESTAMP {
                    super::message_flow::note(value);
                }
            }

            continue;
        }

        if property == properties.accessibility_selected && (tag == Tag::False || tag == Tag::True)
        {
            selected = Some(tag == Tag::True);
            continue;
        }

        cursor.skip_value(tag, 0);
    }

    let Some(selected) = selected else { return };

    let Some(channel) = tracked_value(span.id, TRACK_CHANNEL) else {
        return;
    };

    if selected {
        wire_set_current_channel(channel);
    } else if current_channel() == channel {
        wire_set_current_channel(0);
    }
}

/// The server and channel of a chat on screen, which in a direct message is the only place that names it.
fn timeline_place(identifier: &[u8]) -> Option<(u64, u64)> {
    let mut ids = identifier
        .strip_prefix(TIMELINE_PREFIX)?
        .split(|byte| *byte == b':')
        .map(parse_id);
    let guild = ids.next()?;
    let channel = ids.next_back()?;

    (channel != 0).then_some((guild, channel))
}

/// The direct messages on screen by the node of their timeline, the newest last. No row tells when one is left.
static DIRECT_CHATS: Mutex<Vec<(i32, u64)>> = Mutex::new(Vec::new());

fn direct_chats() -> MutexGuard<'static, Vec<(i32, u64)>> {
    DIRECT_CHATS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn note_chat(timeline: i32, guild: u64, channel: u64) {
    let mut chats = direct_chats();
    chats.retain(|(node, _)| *node != timeline);

    if guild == 0 {
        chats.push((timeline, channel));
    }

    drop(chats);
    wire_set_current_channel(channel);
}

/// Closes the direct messages whose timeline went away for good, back to the one below if there is any.
fn close_left_chats() {
    let mut chats = direct_chats();

    if chats.is_empty() {
        return;
    }

    let current = current_channel();
    let was_open = chats.iter().any(|(_, channel)| *channel == current);
    chats.retain(|(timeline, _)| super::children::node_record(*timeline).is_some());
    let is_open = chats.iter().any(|(_, channel)| *channel == current);
    let below = chats.last().map_or(0, |(_, channel)| *channel);
    drop(chats);

    if was_open && !is_open {
        wire_set_current_channel(below);
    }
}

fn observed_kind(accessibility: bool, text: &[u8]) -> Option<(u8, u64)> {
    if !accessibility {
        let user = avatar_user(text);
        return (user != 0).then_some((TRACK_AVATAR_IMAGE, user));
    }

    [
        (b"message.author:".as_slice(), TRACK_AUTHOR),
        (b"message.avatar:", TRACK_AVATAR),
        (b"message.timestamp:", TRACK_TIMESTAMP),
        (b"navigation.channel:", TRACK_CHANNEL),
    ]
    .into_iter()
    .find_map(|(prefix, kind)| prefixed(text, prefix).map(|value| (kind, value)))
}

fn propagate_avatars(batch: &Batch) {
    let mut learned = Vec::new();

    with_tracked(|tracked| {
        for _ in 0..3 {
            for span in batch.spans {
                if span.op != Op::SetChildren || span.child_count == 0 || span.child_count > 4 {
                    continue;
                }

                for position in 0..span.child_count {
                    let Some(image) = tracked.get(&batch.child(span, position)).copied() else {
                        continue;
                    };

                    if image.kind != TRACK_AVATAR_IMAGE {
                        continue;
                    }

                    let holder = tracked.get(&span.id).copied();

                    match holder.map_or(TRACK_NONE, |holder| holder.kind) {
                        TRACK_AVATAR => {
                            if remember_author(holder.map_or(0, |holder| holder.value), image.value)
                            {
                                learned.push(image.value);
                            }
                        }
                        TRACK_NONE | TRACK_AVATAR_IMAGE => {
                            track(tracked, span.id, TRACK_AVATAR_IMAGE, image.value)
                        }
                        _ => {}
                    }

                    break;
                }
            }
        }
    });

    prefetch_authors(&mut learned);
}

fn stop_tag_motion(slot: &Tags) {
    slot.nodes
        .iter()
        .for_each(|node| super::tween::wire_tween_forget(*node));
}

fn remove_tags(out: &mut Out, slot: &mut Tags) {
    if slot.nodes.is_empty() {
        return;
    }

    out.remove(&slot.nodes);
    stop_tag_motion(slot);
    slot.nodes.clear();
    slot.roots.clear();
    slot.trailing.clear();
    slot.leading.clear();
    slot.absorbed = 0;
}

fn batch_of_length<'a>(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    length: usize,
) -> Batch<'a> {
    let bytes = if bytes.is_null() || length == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(bytes, length) }
    };

    Batch {
        bytes,
        spans: spans_of(pointer, count),
    }
}

fn name_sticker_buttons(batch: &Batch, out: &mut Out, changed: &mut c_int) {
    let accessibility = properties::current().accessibility_id;

    for span in batch
        .spans
        .iter()
        .filter(|span| span.op == Op::SetChildren && span.child_count == 1)
    {
        let only = batch.child(span, 0);

        let Some(sticker) = batch
            .creation(only)
            .and_then(|creation| super::identifiers::sticker_media(batch.bytes, creation))
        else {
            continue;
        };

        let Some(button) = batch.creation(span.id) else {
            continue;
        };

        if super::identifiers::accessibility_id(batch.bytes, button).is_some() {
            continue;
        }

        put_original_once(out, batch.bytes, changed);
        out.update(span.id, 1);
        let name = format!("{}{sticker}", super::identifiers::STICKER_BUTTON_PREFIX);
        out.prop_string(accessibility, name.as_bytes());
    }
}

pub unsafe fn wire_decorate(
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

    let decorator = DECORATOR.get::<AstralDecorator>();

    if decorator.is_none()
        && BACKGROUND_DECORATOR
            .get::<AstralMessageBackgroundDecorator>()
            .is_none()
        && wire_patching_active() == 0
        && !TRACKING.load(Ordering::Acquire)
    {
        return;
    }

    let batch = batch_of_length(bytes, pointer, count, length);
    name_sticker_buttons(&batch, out, changed);
    propagate_avatars(&batch);
    super::message_flow::flush();
    message_backgrounds(&batch, out, changed);

    if let Some(decorator) = decorator {
        decorate_tags(&batch, decorator, out, changed);
    }
}

pub unsafe fn astral_wire_refresh_author_tags(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let Some(decorator) = DECORATOR.get::<AstralDecorator>() else {
        return 0;
    };

    let mut out = Out::batch();
    let mut any = false;
    let slots: Vec<(i32, u64)> = with_decorated(|decorated| {
        decorated
            .iter()
            .filter(|(parent, slot)| **parent != 0 && slot.message != 0)
            .map(|(parent, slot)| (*parent, slot.message))
            .collect()
    });
    let scope = super::refresh_scope::current();

    for (parent, message) in slots {
        let part = super::refresh_scope::Part {
            message,
            ..Default::default()
        };

        if !super::refresh_scope::covers(scope.as_deref(), part) {
            continue;
        }

        let children = without_moved_times(parent, &discord_children(parent));

        if children.is_empty() || children.len() > MAX_TAGGED_CHILDREN {
            continue;
        }

        let Some((tags, count)) = decorate_author(decorator, message) else {
            continue;
        };

        let mut tags = tags;
        let absorbed = absorb_badge(&children, &mut tags[..count]);
        let tags = &tags[..count];
        with_decorated(|decorated| {
            let Some(slot) = decorated.get_mut(&parent) else {
                return;
            };

            let changed = tag_signature(tags) != slot.signature;
            super::refresh_scope::asked(scope.as_deref(), part, changed);

            if !changed {
                return;
            }

            any = true;

            if tags.is_empty() {
                remove_tags(&mut out, slot);
                slot.signature = tag_signature(&[]);
                out.put_children(parent, &children);
                return;
            }

            write_tags(&mut out, parent, &children, tags, absorbed, slot);
        });
    }

    if !any {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}

fn forget_removed_descendants(batch: &Batch) {
    let removed = super::children::removed_descendants();
    let is_gone = |id: i32| batch.creation(id).is_none();

    with_tracked(|tracked| {
        for id in removed.iter() {
            if tracked.contains_key(id) && is_gone(*id) {
                tracked.remove(id);
            }
        }
    });
    with_badges(|badges| {
        for id in removed.iter() {
            if badges.contains_key(id) && is_gone(*id) {
                badges.remove(id);
            }
        }
    });
    with_decorated(|decorated| {
        for id in removed.iter() {
            if decorated.contains_key(id)
                && is_gone(*id)
                && let Some(slot) = decorated.remove(id)
            {
                stop_tag_motion(&slot);
            }
        }
    });
}

fn has_new_author(batch: &Batch, id: i32) -> bool {
    batch
        .list(id)
        .is_some_and(|list| author_in(&batch.children(list, MAX_TAGGED_CHILDREN)).is_some())
}

pub unsafe fn wire_observe_removals(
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

    let batch = batch_of_length(bytes, pointer, count, length);
    forget_removed_descendants(&batch);

    for span in batch.spans.iter().filter(|span| span.op == Op::Remove) {
        for position in 0..span.child_count {
            let id = batch.child(span, position);
            let is_created_again = batch.creation(id).is_some();

            if !is_created_again {
                with_tracked(|tracked| tracked.remove(&id));
                with_badges(|badges| badges.remove(&id));
            }

            with_backgrounds(|backgrounds| {
                if let Some(state) = backgrounds.rows.get_mut(&id) {
                    state.active = false;
                    state.has_original = false;
                }
            });

            if is_created_again && has_new_author(&batch, id) {
                continue;
            }

            let forgotten = with_decorated(|decorated| decorated.remove(&id));

            if let Some(mut slot) = forgotten.filter(|slot| !slot.nodes.is_empty()) {
                put_original_once(out, batch.bytes, changed);
                remove_tags(out, &mut slot);
            }
        }
    }
}

pub unsafe fn wire_observe(bytes: *const u8, pointer: *const Span, count: usize) {
    for span in spans_of(pointer, count) {
        if span.op == Op::Create || span.op == Op::Update {
            observe_properties(super::format::batch_of(bytes, span), span);
        }

        if span.op == Op::Create {
            observe_badge(super::format::batch_of(bytes, span), span);
        }
    }

    if spans_of(pointer, count)
        .iter()
        .any(|span| span.op == Op::Remove)
    {
        close_left_chats();
    }
}

#[cfg(test)]
mod tests;
