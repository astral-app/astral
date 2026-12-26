use super::tag::{Op, Tag};
use astral_base::enums::{Align, Justify};
use core::ffi::{c_char, c_int};
use std::collections::{BTreeMap, VecDeque};

use super::fast_map::{HashMap, HashSet};
use std::ffi::CString;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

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

use super::out::{AstralWireBuffer, Out};

use super::patch::{
    c_strings, message_of_identifier, part_of, read_identifier, wire_mark_refresh_busy,
};

use super::properties;
use super::relative::{self, Elements};

const GIF_CACHE_CAPACITY: usize = 512;
const GIF_TARGET_CAPACITY: usize = 256;
const GIF_PICK_IDENTIFIER: &str = "expression.gif:";

#[derive(Default)]
struct GifPicker {
    sources: VecDeque<(String, String)>,
    targets: HashMap<i32, (i32, String)>,
}

static GIF_PICKER: Mutex<Option<GifPicker>> = Mutex::new(None);

pub fn remember_gif_results(body: &[u8]) {
    let Ok(serde_json::Value::Array(results)) = serde_json::from_slice(body) else {
        return;
    };

    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let picker = picker.get_or_insert_with(GifPicker::default);

    for result in results.iter().take(GIF_CACHE_CAPACITY) {
        let Some(url) = result["url"].as_str().filter(|url| valid_gif_url(url)) else {
            continue;
        };

        for source in ["preview", "src", "gif_src"]
            .into_iter()
            .filter_map(|key| result[key].as_str())
        {
            if !valid_gif_url(source) {
                continue;
            }

            picker.sources.retain(|(previous, _)| previous != source);

            if picker.sources.len() == GIF_CACHE_CAPACITY {
                picker.sources.pop_front();
            }

            picker
                .sources
                .push_back((source.to_owned(), url.to_owned()));
        }
    }
}

fn valid_gif_url(url: &str) -> bool {
    url.len() <= 2048
        && url.starts_with("https://")
        && !url.bytes().any(|byte| byte.is_ascii_whitespace())
}

pub fn gif_pick_url(identifier: &str) -> Option<String> {
    let node = identifier
        .strip_prefix(GIF_PICK_IDENTIFIER)?
        .parse::<i32>()
        .ok()?;

    GIF_PICKER
        .lock()
        .ok()?
        .as_ref()?
        .targets
        .get(&node)
        .map(|(_, url)| url.clone())
}

pub const INSERT_VIEW: c_int = 2;
pub const INSERT_TEXT: c_int = 1;
pub const INSERT_IMAGE: c_int = 3;
pub const INSERT_PLAYER: c_int = 4;
pub const INSERT_LOTTIE: c_int = 5;
pub const INSERT_HSCROLL: c_int = 6;
pub const INSERT_SLIDER: c_int = 7;
pub const INSERT_NATIVE: c_int = 8;
pub const INSERT_INPUT: c_int = 9;
const INPUT_EVENTS: [&[u8]; 2] = [b"changeText", b"submit"];
const INPUT_PLACEHOLDER_COLOR: u32 = 0xFF94_9BA4;
const MAX_NATIVE_PROPS: usize = 64;
const MAX_NATIVE_BYTES: usize = 64 << 10;
const MAX_NATIVE_DEPTH: u32 = 4;
const DEFAULT_SLIDER_STEPS: i32 = 100;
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
const FOLLOW_SEARCH_NODES: usize = 256;
const FOLLOW_ANCESTORS: usize = 3;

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

const MAX_PREFIXES: usize = 32;
const MAX_PREFIX_LENGTH: usize = 256;
const TARGET_CAPACITY: usize = 256;
const SEEN_CAPACITY: usize = 8192;
const TARGET_CHILDREN: usize = 48;
const PATH_BASES: usize = 256;
const PATH_SEPARATOR: u8 = 0x1f;
const ENTER_FADE_MS: f64 = 180.0;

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

#[repr(C)]
#[derive(Clone)]
pub struct AstralInsertNode {
    pub kind: c_int,
    pub parent: c_int,
    pub fields: u32,
    pub text: [c_char; 640],
    pub uri: [c_char; 256],
    pub tap: [c_char; 96],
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
            tap: [0; 96],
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
}

#[derive(Clone)]
struct PathBase {
    node: i32,
    identifier: Vec<u8>,
    resolved: i32,
    searched: Vec<i32>,
    user: u64,
}

impl PathBase {
    /// A search that found nothing is worth repeating only once something it passed has changed.
    fn may_resolve(&self, relisted: &HashSet<i32>) -> bool {
        self.searched.is_empty() || self.searched.iter().any(|node| relisted.contains(node))
    }
}

#[derive(Default)]
struct State {
    prefixes: Vec<Vec<u8>>,
    targets: HashMap<i32, Target>,
    bases: Vec<PathBase>,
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
            .filter(|(_, identifier)| {
                self.prefixes
                    .iter()
                    .any(|prefix| path_steps(prefix, identifier).is_some())
            })
            .map(|(id, identifier)| (*id, identifier.clone()))
            .collect();

        for (id, identifier) in based {
            note_base(self, id, &identifier, 0);
        }

        let matching: Vec<(i32, Vec<u8>)> = self
            .seen
            .iter()
            .filter(|(id, identifier)| {
                prefix_length(&self.prefixes, identifier) > 0 && !self.targets.contains_key(id)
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
type Published = HashMap<i32, (Vec<i32>, bool)>;

static PUBLISHED: Mutex<Option<Published>> = Mutex::new(None);

fn publish(id: i32, target: &Target) {
    if let Ok(mut published) = PUBLISHED.lock() {
        published.get_or_insert_with(HashMap::default).insert(
            id,
            (
                target.inserted[..target.top_level].to_vec(),
                target.at_start,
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
    let prefixes = unsafe { c_strings(prefixes, count, MAX_PREFIXES, MAX_PREFIX_LENGTH) };
    with_state(|state| {
        state.prefixes = prefixes;
        state.adopt_seen();
    });
}

fn prefix_length(prefixes: &[Vec<u8>], identifier: &[u8]) -> usize {
    prefixes
        .iter()
        .find(|prefix| identifier.starts_with(prefix))
        .map_or(0, Vec::len)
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

        let prefixes = state.prefixes.clone();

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

fn property_count(node: &AstralInsertNode) -> u16 {
    let mut count = (node.fields & !(PULSE | FOLLOWED | INSERT_MOTION)).count_ones() as u16;
    count += u16::from(node.fields & ROW != 0);
    count -= u16::from(node.fields & ROW != 0 && node.fields & ALIGN != 0);
    count += u16::from(node.kind == INSERT_TEXT && !text_of(&node.text).is_empty());
    count += u16::from(node.kind == INSERT_IMAGE && !text_of(&node.uri).is_empty());
    count += 6 * u16::from(node.kind == INSERT_PLAYER && !text_of(&node.uri).is_empty());
    count += 2 * u16::from(node.kind == INSERT_LOTTIE && !text_of(&node.uri).is_empty());
    count += 2 * u16::from(node.kind == INSERT_SLIDER);
    count += input_property_count(node);
    count += native_props(node).len() as u16;
    let labelled = !text_of(&node.label).is_empty();
    count += u16::from(labelled);

    if !text_of(&node.tap).is_empty() {
        count += 2;
        let button = node.kind == INSERT_VIEW && !text_of(&node.text).is_empty();
        count += u16::from(button) + u16::from(button && !labelled);
    }

    count
}

struct TextPiece<'a> {
    text: &'a [u8],
    emoji: Option<(u64, bool)>,
}

fn emoji_token(text: &[u8]) -> Option<(usize, &[u8], u64, bool)> {
    let animated = text.starts_with(b"<a:");

    let name_start = if animated {
        3
    } else if text.starts_with(b"<:") {
        2
    } else {
        return None;
    };

    let close = text.iter().take(80).position(|byte| *byte == b'>')?;
    let inner = &text[name_start..close];
    let colon = inner.iter().position(|byte| *byte == b':')?;
    let (name, id) = (&inner[..colon], &inner[colon + 1..]);
    let named = (2..=32).contains(&name.len())
        && name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_');
    let digits = id.len() <= 20 && id.iter().all(u8::is_ascii_digit);
    let id = super::ids::parse_id(id);

    (named && digits && id != 0).then_some((close + 1, name, id, animated))
}

fn text_pieces(text: &[u8]) -> Vec<TextPiece<'_>> {
    let mut pieces = Vec::new();
    let (mut start, mut cursor) = (0, 0);

    while cursor < text.len() && pieces.len() < 64 {
        let Some((length, name, id, animated)) = (text[cursor] == b'<')
            .then(|| emoji_token(&text[cursor..]))
            .flatten()
        else {
            cursor += 1;
            continue;
        };

        if cursor > start {
            pieces.push(TextPiece {
                text: &text[start..cursor],
                emoji: None,
            });
        }

        pieces.push(TextPiece {
            text: name,
            emoji: Some((id, animated)),
        });
        cursor += length;
        start = cursor;
    }

    if pieces.iter().all(|piece| piece.emoji.is_none()) {
        return Vec::new();
    }

    if start < text.len() {
        pieces.push(TextPiece {
            text: &text[start..],
            emoji: None,
        });
    }

    pieces
}

fn put_text(out: &mut Out, node: &AstralInsertNode, text: &[u8]) {
    let properties = properties::current();
    let pieces = text_pieces(text);

    if pieces.is_empty() {
        out.prop_string(properties.text, text);
        return;
    }

    let colored = node.fields & COLOR != 0;

    let side = if node.fields & FONT_SIZE != 0 {
        node.font_size * 1.25
    } else {
        20.0
    };

    out.put16(properties.spans);
    out.put_tag(Tag::Array);
    out.put32(pieces.len() as u32);

    for piece in &pieces {
        out.put_tag(Tag::Map);
        out.put32(1 + u32::from(colored) + u32::from(piece.emoji.is_some()));
        out.prop_string(properties.text, piece.text);

        if colored {
            out.prop_long(properties.color, i64::from(node.color));
        }

        if let Some((id, animated)) = piece.emoji {
            let uri = format!(
                "https://cdn.discordapp.com/emojis/{id}.webp?size=48{}",
                if animated { "&animated=true" } else { "" }
            );
            out.put16(properties.image);
            out.put_tag(Tag::Map);
            out.put32(2);
            out.prop_string(properties.uri, uri.as_bytes());
            out.prop_number(properties.size, side);
        }
    }
}

fn put_long(out: &mut Out, property: u16, value: u32) {
    out.put16(property);
    out.put_tag(Tag::Long);
    out.put(&i64::from(value).to_le_bytes());
}

pub(crate) fn put_node(out: &mut Out, id: i32, node: &AstralInsertNode) {
    let properties = properties::current();

    let kind: &[u8] = match node.kind {
        INSERT_TEXT => b"text",
        INSERT_IMAGE => b"image",
        INSERT_PLAYER => b"player",
        INSERT_LOTTIE => b"lottie",
        INSERT_HSCROLL => b"hscroll",
        INSERT_SLIDER => b"slider",
        INSERT_INPUT => b"input",
        INSERT_NATIVE => text_of(&node.native_kind),
        _ => b"view",
    };

    out.put_op(Op::Create);
    out.put(&id.to_le_bytes());
    out.put16(kind.len() as u16);
    out.put(kind);
    out.prop_count(property_count(node));
    let (text, uri, tap) = (text_of(&node.text), text_of(&node.uri), text_of(&node.tap));

    if node.kind == INSERT_TEXT && !text.is_empty() {
        put_text(out, node, text);
    }

    if node.kind == INSERT_IMAGE && !uri.is_empty() {
        let resolved = super::decorate::icon_uri(uri).unwrap_or_default();
        out.prop_string(properties.uri, &resolved);
    }

    if node.kind == INSERT_LOTTIE && !uri.is_empty() {
        out.prop_string(properties.src, uri);
        out.prop_bool(properties.r#loop, true);
    }

    if node.kind == INSERT_INPUT {
        put_input(out, node, text);
    }

    if node.kind == INSERT_PLAYER && !uri.is_empty() {
        out.prop_string(properties.uri, uri);
        out.prop_bool(properties.playing, true);
        out.prop_bool(properties.looping, false);
        out.prop_bool(properties.keep_awake, false);
        out.prop_bool(properties.start_after_scroll, false);
        out.prop_number(properties.visible_fraction, 0.0);
    }

    let has = |field: u32| node.fields & field != 0;

    if has(PULSE) && node.pulse_ms > 0.0 {
        super::tween::wire_tween_pulse(id, node.pulse_ms, node.pulse_delay_ms);
    } else {
        super::tween::forget_pulse(id);
    }

    for (property, value) in native_props(node) {
        out.put16(property);
        put_native_value(out, value);
    }

    if node.kind == INSERT_SLIDER {
        put_slider(out, id, node);
    } else if has(COLOR) {
        put_long(out, properties.color, node.color);
    }

    if has(TINT) {
        put_long(out, properties.tint, node.color);
    }

    if has(BACKGROUND) && node.kind != INSERT_SLIDER {
        put_long(out, properties.background, node.background);
    }

    if has(RADIUS) {
        out.prop_number(properties.radius, node.radius);
    }

    if has(PADDING) {
        out.prop_quad(properties.padding, node.padding);
    }

    if has(MARGIN) {
        out.prop_quad(properties.margin, node.margin);
    }

    if has(FONT_SIZE) {
        out.prop_number(properties.font_size, node.font_size);
    }

    if has(WIDTH) {
        out.prop_number(properties.width, node.width);
    }

    if has(HEIGHT) {
        out.prop_number(properties.height, node.height);
    }

    if has(BOLD) {
        out.prop_int(
            properties.font_weight,
            if node.font_weight > 0.0 {
                node.font_weight as i32
            } else {
                600
            },
        );
    }

    if has(JUSTIFY) {
        out.prop_string(properties.justify, node.justify.value().as_bytes());
    }

    if has(FILL) {
        out.prop_string(properties.width, b"fill");
    }

    if has(FILL_HEIGHT) {
        out.prop_string(properties.height, b"fill");
    }

    if has(MUTED) {
        out.prop_bool(properties.muted, true);
    }

    if has(COVER) {
        out.prop_string(properties.scale, b"fill");
    }

    if has(ANIMATED) {
        out.prop_bool(properties.animated, true);
    }

    if has(ABSOLUTE) {
        out.prop_bool(properties.absolute, true);
    }

    if has(FIXED) {
        out.prop_number(properties.shrink, 0.0);
    }

    if has(ROW) {
        out.prop_string(properties.direction, b"row");

        if !has(ALIGN) {
            out.prop_string(properties.align, Align::Center.value().as_bytes());
        }
    }

    if has(ALIGN) {
        out.prop_string(properties.align, node.align.value().as_bytes());
    }

    let label = text_of(&node.label);

    if !label.is_empty() {
        out.prop_string(properties.accessibility_label, label);
    }

    if !tap.is_empty() {
        out.prop_string(properties.accessibility_id, tap);

        if node.kind == INSERT_VIEW && !text.is_empty() {
            if label.is_empty() {
                out.prop_string(properties.accessibility_label, text);
            }

            out.prop_string(properties.role, b"button");
        }

        let events: &[&[u8]] = if node.kind == INSERT_SLIDER {
            &[b"change"]
        } else if node.kind == INSERT_INPUT {
            &INPUT_EVENTS
        } else if holds_long_action(tap) {
            &[b"press", b"longPress"]
        } else {
            &[b"press"]
        };

        out.put16(properties.on);
        out.put_tag(Tag::Array);
        out.put32(events.len() as u32);

        for event in events {
            out.put_tag(Tag::String);
            out.put_string(event);
        }
    }
}

fn input_placeholder_properties() -> Option<(u16, u16)> {
    Some((
        properties::property_named("placeholder")?,
        properties::property_named("placeholderColor")?,
    ))
}

fn input_property_count(node: &AstralInsertNode) -> u16 {
    if node.kind != INSERT_INPUT {
        return 0;
    }

    let placeholder =
        !text_of(&node.placeholder).is_empty() && input_placeholder_properties().is_some();

    1 + 2 * u16::from(placeholder)
}

fn put_input(out: &mut Out, node: &AstralInsertNode, value: &[u8]) {
    out.prop_string(properties::current().value, value);
    let placeholder = text_of(&node.placeholder);

    if placeholder.is_empty() {
        return;
    }

    if let Some((text, color)) = input_placeholder_properties() {
        out.prop_string(text, placeholder);
        put_long(out, color, INPUT_PLACEHOLDER_COLOR);
    }
}

fn holds_long_action(tap: &[u8]) -> bool {
    tap.iter()
        .position(|byte| *byte == b'|')
        .is_some_and(|at| tap.get(at + 1).is_some_and(|next| *next != b':'))
}

fn encodable(value: &serde_json::Value, depth: u32) -> bool {
    match value {
        serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => true,
        serde_json::Value::Array(items) => {
            depth < MAX_NATIVE_DEPTH && items.iter().all(|item| encodable(item, depth + 1))
        }
        serde_json::Value::Object(fields) => {
            depth < MAX_NATIVE_DEPTH && fields.values().all(|item| encodable(item, depth + 1))
        }
        serde_json::Value::Null => false,
    }
}

fn property_key(name: &str) -> Option<u16> {
    super::properties::property_named(name)
}

fn native_props(node: &AstralInsertNode) -> Vec<(u16, &serde_json::Value)> {
    let Some(props) = node
        .native_props
        .as_ref()
        .filter(|_| node.kind == INSERT_NATIVE)
    else {
        return Vec::new();
    };

    let properties = properties::current();
    let reserved = [properties.accessibility_id, properties.on];
    let styled = |property: u16| styled_property(node, property);

    props
        .fields
        .iter()
        .filter_map(|(name, value)| Some((property_key(name)?, value)))
        .filter(|(property, _)| !reserved.contains(property) && !styled(*property))
        .collect()
}

fn styled_property(node: &AstralInsertNode, property: u16) -> bool {
    let properties = properties::current();
    let has = |field: u32| node.fields & field != 0;

    (has(COLOR) && property == properties.color)
        || (has(TINT) && property == properties.tint)
        || (has(BACKGROUND) && property == properties.background)
        || (has(RADIUS) && property == properties.radius)
        || (has(PADDING) && property == properties.padding)
        || (has(MARGIN) && property == properties.margin)
        || (has(WIDTH | FILL) && property == properties.width)
        || (has(HEIGHT | FILL_HEIGHT) && property == properties.height)
        || (has(FONT_SIZE) && property == properties.font_size)
}

pub(crate) fn put_native_value(out: &mut Out, value: &serde_json::Value) {
    match value {
        serde_json::Value::Bool(flag) => out.put_tag(Tag::flag(*flag)),
        serde_json::Value::Number(number) => match (number.as_i64(), number.as_f64()) {
            (Some(integer), _) if i32::try_from(integer).is_ok() => {
                out.put_tag(Tag::Int);
                out.put32(integer as i32 as u32);
            }
            (Some(integer), _) => {
                out.put_tag(Tag::Long);
                out.put(&integer.to_le_bytes());
            }
            (None, Some(float)) => {
                out.put_tag(Tag::Double);
                out.put(&float.to_le_bytes());
            }
            (None, None) => {
                out.put_tag(Tag::Int);
                out.put32(0);
            }
        },
        serde_json::Value::String(text) => {
            out.put_tag(Tag::String);
            out.put_string(text.as_bytes());
        }
        serde_json::Value::Array(items) => {
            out.put_tag(Tag::Array);
            out.put32(items.len() as u32);

            for item in items {
                put_native_value(out, item);
            }
        }
        serde_json::Value::Object(fields) => {
            out.put_tag(Tag::Object);
            out.put32(fields.len() as u32);

            for (key, item) in fields {
                out.put_string(key.as_bytes());
                put_native_value(out, item);
            }
        }
        serde_json::Value::Null => out.put_tag(Tag::Null),
    }
}

static SLIDER_STEPS: std::sync::Mutex<BTreeMap<i32, i32>> = std::sync::Mutex::new(BTreeMap::new());
const MAX_TRACKED_SLIDERS: usize = 256;

fn slider_steps_of(node: &AstralInsertNode) -> i32 {
    if node.steps > 0 {
        node.steps
    } else {
        DEFAULT_SLIDER_STEPS
    }
}

fn put_slider(out: &mut Out, id: i32, node: &AstralInsertNode) {
    let properties = properties::current();
    let steps = slider_steps_of(node);
    let position = (node.value.clamp(0.0, 1.0) * f64::from(steps)).round() as i32;
    out.prop_int(properties.value, position);
    out.prop_int(properties.steps, steps);

    if node.fields & COLOR != 0 {
        put_long(out, properties.min_track_tint, node.color);
    }

    if node.fields & BACKGROUND != 0 {
        put_long(out, properties.max_track_tint, node.background);
    }

    let mut tracked = SLIDER_STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if tracked.len() >= MAX_TRACKED_SLIDERS && !tracked.contains_key(&id) {
        tracked.pop_first();
    }

    tracked.insert(id, steps);
}

pub fn slider_fraction(node: i32, position: f64) -> Option<f64> {
    let steps = *SLIDER_STEPS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&node)?;

    position
        .is_finite()
        .then(|| (position / f64::from(steps)).clamp(0.0, 1.0))
}

fn put_children(out: &mut Out, parent: i32, children: &[i32]) {
    out.put_children(parent, children);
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

    let Some((top, start)) = published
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

fn put_target_children(out: &mut Out, id: i32, target: &Target) {
    publish(id, target);

    if unsafe { wire_write_host_layout(out, id) } != 0 {
        return;
    }

    let top = &target.inserted[..target.top_level];

    let leading = if target.at_start {
        top.len()
    } else {
        target.leading.min(top.len())
    };

    let children: Vec<i32> = top[..leading]
        .iter()
        .chain(&target.children)
        .chain(&top[leading..])
        .copied()
        .collect();

    put_children(out, id, &children);
}

#[derive(Clone, Copy, Default)]
struct Surface {
    color: Option<u32>,
    radius: Option<f64>,
}

fn discord_text_color(target: i32) -> Option<u32> {
    discord_color(target, properties::current().color, true).map(|(_, color)| color)
}

fn target_text_color(id: i32, target: &Target) -> Option<u32> {
    discord_text_color(if target.style_source > 0 {
        target.style_source
    } else {
        id
    })
}

/// The background and text colours Discord uses at or below a node, as far as they are known.
pub fn discord_colors(target: i32) -> Option<(u32, u32)> {
    discord_surface(target)
        .color
        .zip(discord_text_color(target))
}

fn discord_surface(target: i32) -> Surface {
    let properties = properties::current();

    let Some((node, color)) = discord_color(target, properties.background, false) else {
        return Surface::default();
    };

    Surface {
        color: Some(color),
        radius: super::theme::tracked_number(node, properties.radius),
    }
}

fn discord_color(target: i32, color: u16, text_only: bool) -> Option<(i32, u32)> {
    let mut root = Some(target);

    for _ in 0..FOLLOW_ANCESTORS {
        let top = root?;
        let mut pending = VecDeque::from([top]);
        let mut visited = 0;

        while let Some(node) = pending.pop_front()
            && visited < FOLLOW_SEARCH_NODES
        {
            visited += 1;

            if (!text_only || node_record(node).is_some_and(|record| record.kind == "text"))
                && let Some(found) =
                    super::theme::tracked_color(node, color).filter(|found| found >> 24 != 0)
            {
                return Some((node, super::theme::shown_color(found)));
            }

            pending.extend(discord_children(node));
        }

        root = discord_parent(top);
    }

    None
}

fn followed(
    nodes: &[AstralInsertNode],
    text: Option<u32>,
    surface: Surface,
) -> Vec<AstralInsertNode> {
    nodes
        .iter()
        .map(|node| {
            let mut node = node.clone();

            if node.fields & INSERT_FOLLOW_TEXT != 0
                && let Some(color) = text
            {
                node.color = color;
                node.fields |= if node.kind == INSERT_IMAGE {
                    TINT
                } else {
                    COLOR
                };
            }

            if node.fields & INSERT_FOLLOW_SURFACE != 0
                && let Some(color) = surface.color
            {
                node.background = color;
                node.fields |= BACKGROUND;
            }

            if node.fields & INSERT_FOLLOW_SURFACE_RADIUS != 0
                && let Some(radius) = surface.radius
            {
                node.radius = radius;
                node.fields |= RADIUS;
            }

            node.fields &= !FOLLOWED;
            node
        })
        .collect()
}

fn build_nodes(
    out: &mut Out,
    target: &mut Target,
    nodes: &[AstralInsertNode],
) -> Vec<(i32, InsertMotion)> {
    let ids: Vec<i32> = nodes.iter().map(|_| wire_allocate_node()).collect();
    let mut motions = Vec::new();

    for (id, node) in ids.iter().zip(nodes) {
        put_node(out, *id, node);
        super::provenance::claim_made(*id, node.owner, "astral.ui.insert");

        if node.fields & INSERT_MOTION != 0 {
            motions.push((*id, node.motion));
        }

        if node.kind == INSERT_PLAYER {
            target.players.push(*id);
        }
    }

    let top: Vec<i32> = nodes
        .iter()
        .zip(&ids)
        .enumerate()
        .filter(|(index, (node, _))| !(node.parent >= 0 && (node.parent as usize) < *index))
        .map(|(_, (_, id))| *id)
        .collect();

    for parent in 0..nodes.len() {
        let children: Vec<i32> = ((parent + 1)..nodes.len())
            .filter(|index| nodes[*index].parent == parent as c_int)
            .map(|index| ids[index])
            .collect();

        if !children.is_empty() {
            put_children(out, ids[parent], &children);
        }
    }

    target.top_level = top.len();
    target.inserted = top;

    for id in ids {
        if !target.inserted.contains(&id) && target.inserted.len() < INSERT_CAPACITY {
            target.inserted.push(id);
        }
    }

    motions
}

fn enter_with_springs(out: &mut Out, host: i32, entering: &[i32]) {
    let names = (
        properties::property_named("fade"),
        properties::property_named("fadeMs"),
        properties::property_named("animateLayout"),
    );

    let (Some(fade), Some(fade_ms), Some(animate_layout)) = names else {
        return;
    };

    if super::motion::enabled(super::motion::Motion::Layout) {
        out.update(host, 1);
        out.prop_bool(animate_layout, true);
    }

    if !super::motion::enabled(super::motion::Motion::Fade) {
        return;
    }

    for node in entering {
        out.update(*node, 2);
        out.prop_bool(fade, true);
        out.prop_number(fade_ms, ENTER_FADE_MS);
    }
}

struct Fnv(u64);

impl Fnv {
    fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn text(&mut self, field: &[c_char]) {
        let text = text_of(field);
        self.bytes(&text.len().to_le_bytes());
        self.bytes(text);
    }

    fn numbers(&mut self, values: &[f64]) {
        for value in values {
            self.bytes(&value.to_bits().to_le_bytes());
        }
    }

    fn node(&mut self, node: &AstralInsertNode) {
        self.bytes(&node.owner.to_le_bytes());
        self.bytes(&node.kind.to_le_bytes());
        self.bytes(&node.parent.to_le_bytes());
        self.bytes(&node.fields.to_le_bytes());

        for field in [
            &node.text[..],
            &node.uri,
            &node.tap,
            &node.native_kind,
            &node.label,
            &node.placeholder,
        ] {
            self.text(field);
        }

        if let Some(props) = &node.native_props {
            self.bytes(props.text.as_bytes());
        }

        self.bytes(&node.color.to_le_bytes());
        self.bytes(&node.background.to_le_bytes());
        self.numbers(&[
            node.radius,
            node.font_size,
            node.font_weight,
            node.width,
            node.height,
            node.pulse_ms,
            node.pulse_delay_ms,
            node.motion.opacity,
            node.motion.x,
            node.motion.y,
            node.motion.scale,
            node.motion.duration_ms,
            node.motion.delay_ms,
            node.value,
        ]);
        self.bytes(&[u8::from(node.motion.spring), u8::from(node.motion.looping)]);

        for inset in node.padding.iter().chain(&node.margin) {
            self.bytes(&inset.to_bits().to_le_bytes());
        }

        self.bytes(&[node.justify as u8, node.align as u8]);
        self.bytes(&node.steps.to_le_bytes());
    }
}

fn built_signature(nodes: &[AstralInsertNode], at_start: c_int) -> u64 {
    let mut hash = Fnv(0xcbf2_9ce4_8422_2325);

    for node in nodes {
        hash.node(node);
    }

    hash.bytes(&at_start.to_le_bytes());

    hash.0
}

fn evaluate(
    out: &mut Out,
    prefixes: &[Vec<u8>],
    id: i32,
    target: &mut Target,
    keep_unchanged: bool,
) -> bool {
    let Some(inserter) = INSERTER.get::<NodeInserter>() else {
        return false;
    };

    let (Ok(identifier), Ok(kind)) = (
        CString::new(target.identifier.clone()),
        CString::new(target.kind.clone()),
    ) else {
        return false;
    };

    let (Ok(parent), Ok(label)) = (
        CString::new(target.parent.clone()),
        CString::new(target.label.clone()),
    ) else {
        return false;
    };

    let mut message = message_of_identifier(&target.identifier);

    if message == 0 && target.identifier == b"message-row" {
        message = wire_row_message(id);
    }

    let context = AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: kind.as_ptr(),
        key: prefix_length(prefixes, &target.identifier),
        message_id: message,
        author_id: if message != 0 {
            wire_message_author(message)
        } else {
            target.user
        },
        channel_id: current_channel(),
        parent: if target.parent.is_empty() {
            core::ptr::null()
        } else {
            parent.as_ptr()
        },
        node: id,
        checked: target.checked.map_or(-1, c_int::from),
        label: if target.label.is_empty() {
            core::ptr::null()
        } else {
            label.as_ptr()
        },
    };

    let capacity = insert_capacity(&target.identifier);
    let mut nodes = vec![AstralInsertNode::empty(); capacity];
    let mut at_start = 0;
    let count = unsafe { inserter(&context, nodes.as_mut_ptr(), capacity, &mut at_start) };

    if count < 0 {
        wire_mark_refresh_busy();
        return false;
    }

    if count == 0 && target.inserted.is_empty() {
        return false;
    }

    let built = &nodes[..(count as usize).min(capacity)];
    let signature = built_signature(built, at_start);

    if keep_unchanged && count > 0 && !target.inserted.is_empty() && signature == target.built {
        return false;
    }

    let appearing = target.built != 0 && target.inserted.is_empty();
    target.built = signature;
    remove_inserted(out, target);
    target.at_start = at_start == 1;
    target.leading = usize::try_from(at_start.saturating_sub(LEADING_OFFSET)).unwrap_or(0);
    let mut motions = Vec::new();

    if count > 0 {
        let followed_nodes;

        let built = if built.iter().any(|node| node.fields & FOLLOWED != 0) {
            let wants = |flag: u32| built.iter().any(|node| node.fields & flag != 0);

            let text = if wants(INSERT_FOLLOW_TEXT) {
                target_text_color(id, target)
            } else {
                None
            };

            let surface = if wants(INSERT_FOLLOW_SURFACE | INSERT_FOLLOW_SURFACE_RADIUS) {
                discord_surface(id)
            } else {
                Surface::default()
            };

            followed_nodes = followed(built, text, surface);
            &followed_nodes[..]
        } else {
            built
        };

        motions = build_nodes(out, target, built);

        if appearing {
            enter_with_springs(out, id, &target.inserted[..target.top_level]);
        }
    }

    put_target_children(out, id, target);

    for (node, motion) in motions {
        super::tween::wire_tween_motion(out, node, motion);
    }

    true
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

struct Writer<'a> {
    out: &'a mut Out,
    changed: &'a mut c_int,
    original: &'a [u8],
}

impl Writer<'_> {
    fn append(&mut self, staged: &Out) {
        if *self.changed == 0 {
            self.out.put(self.original);
        }

        *self.changed = 1;
        self.out
            .put(unsafe { core::slice::from_raw_parts(staged.bytes, staged.length) });
    }
}

fn insert_at_paths(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    base: &mut PathBase,
    writer: &mut Writer,
) {
    let prefixes = state.prefixes.clone();

    for prefix in &prefixes {
        let Some(steps) = path_steps(prefix, &base.identifier) else {
            continue;
        };

        let resolved = follow_path(bytes, spans, base.node, steps, &mut base.searched);

        if resolved <= 0 {
            continue;
        }

        base.resolved = resolved;

        if state.targets.contains_key(&resolved) || !state.has_room_for(resolved) {
            continue;
        }

        let wildcard = split_path(prefix).is_some();

        let mut target = Target {
            identifier: if wildcard {
                base.identifier.clone()
            } else {
                prefix.clone()
            },
            kind: if wildcard {
                steps.to_vec()
            } else {
                b"view".to_vec()
            },
            user: if base.user != 0 {
                base.user
            } else {
                batch_avatar_user(spans)
            },
            ..Target::default()
        };

        if let Some(creation) =
            unsafe { wire_creation(spans.as_ptr(), spans.len(), resolved).as_ref() }
        {
            remember_state(&mut target, batch_of(bytes, creation), creation);
        }

        match list_children(bytes, spans, resolved) {
            Some(children) => remember_children(&mut target, children.into_iter()),
            None => {
                target.children = known_children(resolved)
                    .into_iter()
                    .take(TARGET_CHILDREN)
                    .collect()
            }
        }

        let mut staged = Out::default();

        if evaluate(&mut staged, &prefixes, resolved, &mut target, false) {
            writer.append(&staged);
        }

        staged.discard();
        state.track(resolved, target);
    }
}

fn resolve_paths(state: &mut State, bytes: *const u8, spans: &[Span], writer: &mut Writer) {
    let mut bases = core::mem::take(&mut state.bases);
    let relisted: HashSet<i32> = spans
        .iter()
        .filter(|span| span.op != Op::Remove && span.op != Op::SetRoot)
        .map(|span| span.id)
        .collect();

    for base in &mut bases {
        if base.resolved != 0 && state.targets.contains_key(&base.resolved) {
            continue;
        }

        if !base.may_resolve(&relisted) {
            continue;
        }

        base.searched.clear();
        insert_at_paths(state, bytes, spans, base, writer);
    }

    state.bases = bases;
}

fn remember_state(target: &mut Target, data: &[u8], span: &Span) {
    let properties = properties::current();
    target.checked = find_flag(data, span, properties.accessibility_checked);
    target.label = find_string(data, span, properties.accessibility_label)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
}

fn image_selector(prefixes: &[Vec<u8>], namespace: &[u8], uri: &[u8]) -> bool {
    prefixes
        .iter()
        .filter_map(|prefix| prefix.strip_prefix(namespace))
        .any(|selector| !selector.is_empty() && uri.starts_with(selector))
}

fn image_parent(bytes: *const u8, spans: &[Span], node: i32) -> i32 {
    let parent = unsafe { wire_parent_of(bytes, spans.as_ptr(), spans.len(), node) };

    if parent > 0 {
        parent
    } else {
        wire_discord_parent(node)
    }
}

fn containing_sheet(bytes: *const u8, spans: &[Span], mut node: i32) -> Option<i32> {
    for _ in 0..PICKER_ANCESTORS {
        if node <= 0 {
            break;
        }

        if let Some(creation) = unsafe { wire_creation(spans.as_ptr(), spans.len(), node).as_ref() }
            && type_is(batch_of(bytes, creation), creation, b"sheet")
        {
            return Some(node);
        }

        node = image_parent(bytes, spans, node);
    }

    None
}

fn in_picker_preview(bytes: *const u8, spans: &[Span], node: i32) -> bool {
    let Some(sheet) = containing_sheet(bytes, spans, node) else {
        return false;
    };

    spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .any(|span| {
            super::identifiers::accessibility_id(batch_of(bytes, span), span)
                .is_some_and(|name| name.starts_with(b"draft-sheet-"))
                && containing_sheet(bytes, spans, span.id) == Some(sheet)
        })
}

fn gif_tile_image(bytes: *const u8, spans: &[Span], span: &Span) -> Option<(i32, i32)> {
    let data = batch_of(bytes, span);

    if span.op == Op::Create && type_is(data, span, b"image") {
        let parent = image_parent(bytes, spans, span.id);
        return (parent > 0).then_some((parent, span.id));
    }

    (span.op == Op::SetChildren && span.child_count == 1).then(|| (span.id, child(data, span, 0)))
}

fn image_uri(bytes: *const u8, spans: &[Span], image: i32) -> Option<String> {
    let Some(creation) = (unsafe { wire_creation(spans.as_ptr(), spans.len(), image).as_ref() })
    else {
        return super::media::media_of(image);
    };

    let data = batch_of(bytes, creation);

    if !type_is(data, creation, b"image") {
        return None;
    }

    find_string(data, creation, properties::current().uri)
        .and_then(|uri| core::str::from_utf8(uri).ok())
        .map(str::to_owned)
}

fn single_child_stack(bytes: *const u8, spans: &[Span], parent: i32, image: i32) -> bool {
    let typed = unsafe { wire_creation(spans.as_ptr(), spans.len(), parent).as_ref() }
        .is_none_or(|creation| type_is(batch_of(bytes, creation), creation, b"stack"));
    let children = list_children(bytes, spans, parent)
        .unwrap_or_else(|| super::children::discord_children(parent));

    typed && children == [image]
}

fn inside_expression_picker(state: &State, bytes: *const u8, spans: &[Span], parent: i32) -> bool {
    let mut ancestor = image_parent(bytes, spans, parent);

    for _ in 0..PICKER_ANCESTORS {
        if ancestor <= 0 {
            return false;
        }

        if state
            .seen
            .get(&ancestor)
            .is_some_and(|id| id == b"xp-sheet")
        {
            return true;
        }

        ancestor = image_parent(bytes, spans, ancestor);
    }

    false
}

fn remember_gif_tap(
    state: &State,
    bytes: *const u8,
    spans: &[Span],
    span: &Span,
    writer: &mut Writer,
) {
    let Some((parent, image)) = gif_tile_image(bytes, spans, span) else {
        return;
    };

    if state.seen.contains_key(&parent) {
        return;
    }

    let Some(uri) = image_uri(bytes, spans, image).filter(|uri| valid_gif_url(uri)) else {
        return;
    };

    if !single_child_stack(bytes, spans, parent, image)
        || !inside_expression_picker(state, bytes, spans, parent)
    {
        return;
    }

    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let picker = picker.get_or_insert_with(GifPicker::default);

    if picker
        .targets
        .get(&parent)
        .is_some_and(|(known, _)| *known == image)
    {
        return;
    }

    let url = picker
        .sources
        .iter()
        .rev()
        .find(|(source, _)| *source == uri)
        .map_or(uri, |(_, url)| url.clone());

    if picker.targets.len() >= GIF_TARGET_CAPACITY
        && let Some(oldest) = picker.targets.keys().min().copied()
    {
        picker.targets.remove(&oldest);
    }

    picker.targets.insert(parent, (image, url));
    let mut staged = Out::default();
    staged.update(parent, 1);
    staged.prop_string(
        properties::current().accessibility_id,
        format!("{GIF_PICK_IDENTIFIER}{parent}").as_bytes(),
    );
    writer.append(&staged);
    staged.discard();
}

fn forget_gif_taps(bytes: *const u8, spans: &[Span]) {
    let Ok(mut picker) = GIF_PICKER.lock() else {
        return;
    };

    let Some(picker) = picker.as_mut() else {
        return;
    };

    for span in spans {
        if span.op == Op::Create {
            picker.targets.remove(&span.id);
            picker.targets.retain(|_, (image, _)| *image != span.id);
        } else if span.op == Op::Update
            && find_string(batch_of(bytes, span), span, properties::current().uri).is_some()
        {
            picker.targets.retain(|_, (image, _)| *image != span.id);
        } else if span.op == Op::Remove {
            let data = batch_of(bytes, span);

            for position in 0..span.child_count {
                let removed = child(data, span, position);
                picker.targets.remove(&removed);
                picker.targets.retain(|_, (image, _)| *image != removed);
            }
        }
    }
}

fn insert_at_image(
    state: &mut State,
    bytes: *const u8,
    spans: &[Span],
    span: &Span,
    writer: &mut Writer,
) {
    let data = batch_of(bytes, span);
    let properties = properties::current();

    let Some(uri) = find_string(data, span, properties.uri) else {
        return;
    };

    let namespace = if image_selector(&state.prefixes, PICKER_IMAGE_SELECTOR, uri)
        && in_picker_preview(bytes, spans, span.id)
    {
        PICKER_IMAGE_SELECTOR
    } else if image_selector(&state.prefixes, IMAGE_SELECTOR, uri) {
        IMAGE_SELECTOR
    } else {
        return;
    };

    let parent = image_parent(bytes, spans, span.id);

    if parent <= 0 || state.targets.contains_key(&parent) || !state.has_room_for(parent) {
        return;
    }

    let creation = unsafe { wire_creation(spans.as_ptr(), spans.len(), parent).as_ref() };
    let parent_identifier = creation
        .and_then(|creation| read_identifier(batch_of(bytes, creation), creation))
        .map(|(identifier, _)| identifier.to_vec())
        .unwrap_or_default();
    let mut identifier = namespace.to_vec();
    identifier.extend_from_slice(uri);

    let mut target = Target {
        image: span.id,
        identifier,
        parent: parent_identifier,
        kind: b"image".to_vec(),
        ..Target::default()
    };

    if let Some(children) = list_children(bytes, spans, parent) {
        remember_children(&mut target, children.into_iter());
    }

    let prefixes = state.prefixes.clone();
    let mut staged = Out::default();

    if evaluate(&mut staged, &prefixes, parent, &mut target, false) {
        writer.append(&staged);
    }

    staged.discard();
    state.track(parent, target);
}

fn clear_abandoned(state: &mut State, bytes: *const u8, spans: &[Span], writer: &mut Writer) {
    let gone = super::children::removed_descendants();

    for (id, mut target) in core::mem::take(&mut state.abandoned) {
        if gone.contains(&id) || removed_in(bytes, spans, id) {
            state.orphaned_players.append(&mut target.players);
            continue;
        }

        if !spans.is_empty()
            && let Some(children) = list_children(bytes, spans, id)
        {
            remember_children(&mut target, children.into_iter());
        }

        let mut staged = Out::default();
        remove_inserted(&mut staged, &mut target);

        if !state.targets.contains_key(&id) {
            put_target_children(&mut staged, id, &target);
            unpublish(id);
        }

        writer.append(&staged);
        staged.discard();
    }
}

fn removed_in(bytes: *const u8, spans: &[Span], id: i32) -> bool {
    spans
        .iter()
        .filter(|span| span.op == Op::Remove)
        .any(|span| {
            let data = batch_of(bytes, span);
            (0..span.child_count).any(|position| child(data, span, position) == id)
        })
}

fn remove_orphans(state: &mut State, writer: &mut Writer) {
    if state.orphans.is_empty() {
        return;
    }

    let mut staged = Out::default();
    stop_players(&mut staged, &mut state.orphaned_players);
    staged.put_op(Op::Remove);
    staged.put32(state.orphans.len() as u32);

    for id in state.orphans.drain(..) {
        staged.put(&id.to_le_bytes());
    }

    writer.append(&staged);
    staged.discard();
}

fn note_bases(state: &mut State, bytes: *const u8, spans: &[Span]) {
    for span in spans {
        let data = batch_of(bytes, span);

        if span.op == Op::Remove {
            let removed: Vec<i32> = (0..span.child_count)
                .map(|position| child(data, span, position))
                .collect();
            state.bases.retain(|base| !removed.contains(&base.node));
            continue;
        }

        if span.op != Op::Create && span.op != Op::Update {
            continue;
        }

        let Some(identifier) = super::identifiers::accessibility_id(data, span) else {
            continue;
        };

        if !state
            .prefixes
            .iter()
            .any(|prefix| path_steps(prefix, identifier).is_some())
        {
            continue;
        }

        note_base(state, span.id, identifier, batch_avatar_user(spans));
    }
}

fn note_base(state: &mut State, node: i32, identifier: &[u8], user: u64) {
    if let Some(existing) = state.bases.iter().find(|base| base.node == node)
        && existing.identifier == identifier
    {
        return;
    }

    if let Some(stale) = state
        .bases
        .iter()
        .find(|base| base.node == node)
        .map(|base| base.resolved)
        && stale > 0
    {
        if let Some(target) = state
            .targets
            .get(&stale)
            .filter(|target| target.players.is_empty())
        {
            state.orphans.extend(target.inserted.iter().copied());
        }

        state.discard(stale);
    }

    let base = PathBase {
        node,
        identifier: identifier.to_vec(),
        resolved: 0,
        searched: Vec::new(),
        user,
    };

    match state
        .bases
        .iter()
        .position(|existing| existing.node == node)
    {
        Some(index) => state.bases[index] = base,
        None if state.bases.len() < PATH_BASES => state.bases.push(base),
        None => state.bases[node.unsigned_abs() as usize % PATH_BASES] = base,
    }
}

fn follow_image(
    state: &mut State,
    prefixes: &[Vec<u8>],
    data: &[u8],
    span: &Span,
    writer: &mut Writer,
) {
    let Some((parent, target)) = state
        .targets
        .iter_mut()
        .find(|(_, target)| target.image == span.id)
    else {
        return;
    };

    let Some(uri) = find_string(data, span, properties::current().uri) else {
        return;
    };

    let namespace = if target.identifier.starts_with(PICKER_IMAGE_SELECTOR) {
        PICKER_IMAGE_SELECTOR
    } else {
        IMAGE_SELECTOR
    };

    let identifier = [namespace, uri].concat();

    if target.identifier == identifier {
        return;
    }

    target.identifier = identifier;
    let mut staged = Out::default();

    if evaluate(&mut staged, prefixes, *parent, target, false) {
        writer.append(&staged);
    }

    staged.discard();
}

fn retarget(
    state: &mut State,
    prefixes: &[Vec<u8>],
    data: &[u8],
    span: &Span,
    writer: &mut Writer,
) {
    let Some(identifier) = super::identifiers::accessibility_id(data, span) else {
        return;
    };

    let tracked = state
        .targets
        .get(&span.id)
        .map(|target| target.identifier.clone());

    if tracked.as_deref() == Some(identifier) {
        return;
    }

    if prefix_length(prefixes, identifier) == 0 {
        if tracked.is_some() {
            state.abandon(span.id);
        }

        return;
    }

    if !state.has_room_for(span.id) {
        return;
    }

    let mut target = state.targets.remove(&span.id).unwrap_or_else(|| Target {
        children: known_children(span.id)
            .into_iter()
            .take(TARGET_CHILDREN)
            .collect(),
        ..Target::default()
    });
    target.identifier = identifier.to_vec();
    let mut staged = Out::default();

    if evaluate(&mut staged, prefixes, span.id, &mut target, false) {
        writer.append(&staged);
    }

    staged.discard();
    state.track(span.id, target);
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

        let prefixes = state.prefixes.clone();
        let follows_images = prefixes.iter().any(|prefix| {
            prefix.starts_with(IMAGE_SELECTOR) || prefix.starts_with(PICKER_IMAGE_SELECTOR)
        });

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

                    if prefix_length(&prefixes, identifier) == 0 {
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
        let prefixes = state.prefixes.clone();
        let mut any = false;

        for (id, target) in state.targets.iter_mut() {
            let part = super::refresh_scope::Part {
                user: target.user,
                ..part_of(*id, &target.identifier)
            };

            if !super::refresh_scope::covers(scope.as_deref(), part) {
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
mod gif_tap_tests {
    use super::*;
    use crate::format::scan;

    #[test]
    fn gif_taps_route_only_a_known_picker_result_and_forget_reused_images() {
        let source = "https://static.klipy.com/result.webp";
        let link = "https://klipy.com/gifs/result";
        remember_gif_results(
            serde_json::json!([{ "preview": source, "url": link }])
                .to_string()
                .as_bytes(),
        );

        let properties = properties::current();
        let mut batch = Out::batch();
        batch.create(1, b"sheet", 1);
        batch.prop_string(properties.accessibility_id, b"xp-sheet");

        for (target, image) in [(2, 3), (4, 5)] {
            batch.create(target, b"stack", 0);
            batch.create(image, b"image", 1);
            batch.prop_string(properties.uri, source.as_bytes());
            batch.put_children(target, &[image]);
        }

        batch.put_children(1, &[2]);

        let original = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
        let mut spans = [Span::default(); 16];
        let count = scan(original, &mut spans).expect("gif fixture");
        let spans = &spans[..count];
        let mut state = State::default();
        state.note_seen(batch.bytes, spans);
        let mut output = Out::default();
        let mut changed = 0;

        let mut writer = Writer {
            out: &mut output,
            changed: &mut changed,
            original,
        };

        for span in spans {
            if span.op == Op::Create {
                remember_gif_tap(&state, batch.bytes, spans, span, &mut writer);
            }
        }

        assert_eq!(gif_pick_url("expression.gif:2").as_deref(), Some(link));
        assert_eq!(gif_pick_url("expression.gif:4"), None);
        assert_eq!(changed, 1);

        let mut removal = Out::batch();
        removal.remove(&[3]);
        let bytes = unsafe { core::slice::from_raw_parts(removal.bytes, removal.length) };
        let mut removed = [Span::default(); 4];
        let count = scan(bytes, &mut removed).expect("remove image");
        forget_gif_taps(removal.bytes, &removed[..count]);
        assert_eq!(gif_pick_url("expression.gif:2"), None);
        batch.discard();
        output.discard();
        removal.discard();
    }

    #[test]
    fn gif_taps_route_an_image_attached_in_a_later_batch() {
        let source = "https://static.klipy.com/later-tile.webp";
        let properties = properties::current();
        let mut created = Out::batch();
        created.create(21, b"image", 1);
        created.prop_string(properties.uri, source.as_bytes());
        let mut created_spans = [Span::default(); 4];
        let count = scan(
            unsafe { core::slice::from_raw_parts(created.bytes, created.length) },
            &mut created_spans,
        )
        .expect("image");
        unsafe { crate::media::wire_track_media(created.bytes, created_spans.as_ptr(), count) };

        let mut attached = Out::batch();
        attached.create(19, b"sheet", 1);
        attached.prop_string(properties.accessibility_id, b"xp-sheet");
        attached.create(20, b"stack", 0);
        attached.put_children(20, &[21]);
        attached.put_children(19, &[20]);
        let original = unsafe { core::slice::from_raw_parts(attached.bytes, attached.length) };
        let mut spans = [Span::default(); 8];
        let count = scan(original, &mut spans).expect("attach");
        let spans = &spans[..count];
        let mut state = State::default();
        state.note_seen(attached.bytes, spans);
        let mut output = Out::default();
        let mut changed = 0;

        let mut writer = Writer {
            out: &mut output,
            changed: &mut changed,
            original,
        };

        for span in spans
            .iter()
            .filter(|span| span.op == Op::Create || span.op == Op::SetChildren)
        {
            remember_gif_tap(&state, attached.bytes, spans, span, &mut writer);
        }

        assert_eq!(gif_pick_url("expression.gif:20").as_deref(), Some(source));
        assert_eq!(changed, 1);
        created.discard();
        attached.discard();
        output.discard();
    }
}

#[cfg(test)]
mod follow_text_tests {
    use super::*;
    use crate::format::scan;

    fn observe(batch: &Out) {
        let original = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
        let mut spans = [Span::default(); 16];
        let mut count = scan(original, &mut spans).expect("profile fixture");
        let mut length = 0;

        let expanded = unsafe {
            super::super::children::wire_expand_child_edits(
                batch.bytes,
                batch.length,
                spans.as_mut_ptr(),
                &mut count,
                &mut length,
            )
        };

        assert!(expanded.is_null());
        unsafe { super::super::theme::wire_track_colors(batch.bytes, spans.as_ptr(), count) };
    }

    #[test]
    fn follows_the_colour_of_discord_text_near_the_target() {
        let properties = properties::current();
        let mut batch = Out::batch();
        batch.create(7_001, b"view", 0);
        batch.create(7_002, b"view", 1);
        batch.prop_long(properties.color, 0xFF00_00FF);
        batch.create(7_003, b"text", 2);
        batch.prop_string(properties.text, b"Bio");
        batch.prop_long(properties.color, 0xFF11_2C01);
        batch.create(7_004, b"view", 0);
        batch.put_children(7_002, &[7_003]);
        batch.put_children(7_001, &[7_002, 7_004]);
        observe(&batch);
        assert_eq!(discord_text_color(7_001), Some(0xFF11_2C01));
        assert_eq!(discord_text_color(7_004), Some(0xFF11_2C01));
        assert_eq!(discord_text_color(7_999), None);
        batch.discard();
    }

    #[test]
    fn profile_pages_follow_the_body_instead_of_the_header_button() {
        let properties = properties::current();
        let mut batch = Out::batch();
        batch.create(7_101, b"view", 0);
        batch.create(7_102, b"text", 1);
        batch.prop_long(properties.color, 0xFFFF_FFFF);
        batch.create(7_103, b"hscroll", 0);
        batch.create(7_104, b"text", 1);
        batch.prop_long(properties.color, 0xFF11_1111);
        batch.create(7_105, b"view", 0);
        batch.put_children(7_103, &[7_104]);
        batch.put_children(7_101, &[7_102, 7_103, 7_105]);
        observe(&batch);

        let target = Target {
            style_source: 7_103,
            ..Target::default()
        };

        assert_eq!(target_text_color(7_105, &target), Some(0xFF11_1111));
        batch.discard();
    }

    #[test]
    fn colours_followers_and_clears_the_flag() {
        let mut text = AstralInsertNode::empty();
        text.kind = INSERT_TEXT;
        text.fields = INSERT_FOLLOW_TEXT | BOLD;
        let mut icon = AstralInsertNode::empty();
        icon.kind = INSERT_IMAGE;
        icon.fields = INSERT_FOLLOW_TEXT;
        let mut fixed = AstralInsertNode::empty();
        fixed.kind = INSERT_TEXT;
        fixed.fields = COLOR;
        fixed.color = 0xFFFF_FFFF;
        let mut dock = AstralInsertNode::empty();
        dock.kind = INSERT_VIEW;
        dock.fields = INSERT_FOLLOW_SURFACE;
        dock.fields |= INSERT_FOLLOW_SURFACE_RADIUS;

        let surface = Surface {
            color: Some(0xFF20_2024),
            radius: Some(20.0),
        };

        let resolved = followed(
            &[text.clone(), icon.clone(), fixed, dock],
            Some(0xFF11_2C01),
            surface,
        );
        assert_eq!(
            (resolved[0].fields, resolved[0].color),
            (COLOR | BOLD, 0xFF11_2C01)
        );
        assert_eq!((resolved[1].fields, resolved[1].color), (TINT, 0xFF11_2C01));
        assert_eq!(
            (resolved[2].fields, resolved[2].color),
            (COLOR, 0xFFFF_FFFF)
        );
        assert_eq!(
            (
                resolved[3].fields,
                resolved[3].background,
                resolved[3].radius
            ),
            (BACKGROUND | RADIUS, 0xFF20_2024, 20.0)
        );
        let unresolved = followed(&[text.clone(), icon], None, Surface::default());
        assert_eq!((unresolved[0].fields, unresolved[1].fields), (BOLD, 0));
        assert_eq!(property_count(&text), property_count(&unresolved[0]));
    }
}

#[cfg(test)]
mod node_tests {
    use super::*;
    use crate::format::scan;

    #[test]
    fn a_moving_node_writes_as_many_properties_as_it_counts() {
        let mut node = AstralInsertNode::empty();
        node.kind = INSERT_VIEW;
        node.fields = BACKGROUND | INSERT_MOTION;
        node.background = 0xFF23_A55A;
        node.motion.opacity = 0.2;

        let mut batch = Out::batch();
        put_node(&mut batch, 7, &node);
        batch.create(8, b"stack", 0);

        let written = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
        let mut spans = [Span::default(); 4];

        assert_eq!(scan(written, &mut spans), Some(2));
    }

    #[test]
    fn a_held_action_listens_for_long_presses_too() {
        let held = |tap: &str| {
            let mut node = AstralInsertNode::empty();
            node.kind = INSERT_VIEW;
            write_tap(&mut node, tap);
            let mut batch = Out::batch();
            put_node(&mut batch, 7, &node);
            let written = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
            let mut spans = [Span::default(); 2];
            assert_eq!(scan(written, &mut spans), Some(1));
            written.windows(9).any(|window| window == b"longPress")
        };

        assert!(held("astral.tap.1:open|menu:5"));
        assert!(held("astral.tap.1:|menu:5"));
        assert!(!held("astral.tap.1:open:5"));
        assert!(!held("astral.tap.1:open|:5"));
    }

    fn write_tap(node: &mut AstralInsertNode, tap: &str) {
        for (slot, byte) in node.tap.iter_mut().zip(tap.bytes()) {
            *slot = byte as c_char;
        }
    }
}
