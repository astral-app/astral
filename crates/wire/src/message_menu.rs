use super::fast_map::HashMap;
use super::tag::{Op, Tag};
use core::ffi::{CStr, c_char, c_int};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use super::abi::{Callback, prefixed};
use super::clone::{Change, clone_creation};

use super::format::{
    Span, batch_of, child, find_string, property_cursor, spans_of, type_is, wire_child_list,
    wire_creation, wire_first_of_type, wire_parent_of,
};

use super::out::Out;
use super::properties;

#[repr(C)]
pub struct AstralMenuEntry {
    pub action_id: [c_char; 64],
    pub label: [c_char; 256],
    pub icon: [c_char; 160],
    pub after: [c_char; 160],
    pub danger: c_int,
    pub before_delete: c_int,
}

pub type MenuProvider = unsafe fn(*mut AstralMenuEntry, usize) -> usize;

pub type PopoverProvider = unsafe fn(*const c_char, *mut AstralMenuEntry, usize) -> usize;

const LABEL_DEPTH: c_int = 4;
const MESSAGE_ROW_CAPACITY: usize = 4096;
const MAX_ROW_DEPTH: usize = 64;
const MAX_ENTRIES: usize = 12;
const MAX_SUBTREE: usize = 256;
const MAX_GROUP_CHILDREN: u32 = 64;
const MAX_LISTS: usize = 16;
const MAX_LIST_ROWS: u32 = 512;
const FIRST_MENU_ID: i32 = 0x7d00_0000;
const MENU_ID_RANGE: i32 = 0x00f0_0000;
const ACTION_PREFIX: &[u8] = b"message.actions.";
const POPOVER_TITLE: &[u8] = b"menu-title";
const POPOVER_ROW_PREFIX: &[u8] = b"menu-row-";
const POPOVER_FIRST_ROW: &[u8] = b"menu-row-0";
const POPOVER_MIDDLE_ROW: &[u8] = b"menu-row-1";
const CHANNEL_SHEET_ANCHOR: &[u8] = b"Copy Channel ID";
const CHANNEL_SHEET_ANCHOR_ICONS: [&[u8]; 3] = [
    b"res://ic_mana_id",
    b"res://ic_mana_bell_slash",
    b"res://ic_mana_bell",
];
const CHANNEL_SHEET_TITLE_PREFIX: &[u8] = b"channel:";
const PROFILE_MENU_TITLE_PREFIX: &[u8] = b"user:";
const ROW_CLONE_DEPTH: u32 = 4;
const SKIPPED_ACTIONS: [&[u8]; 3] = [b"quick_reaction", b"add_reaction", b"root"];

const MESSAGE_PREFIXES: [&CStr; 4] = [
    c"message.content:",
    c"message.author:",
    c"message.avatar:",
    c"message.timestamp:",
];

#[derive(Clone, Default)]
struct ListWindow {
    list: i32,
    first: i64,
    count: i64,
    rows: Vec<i32>,
}

impl ListWindow {
    fn start(&self) -> i64 {
        let rows = self.rows.len() as i64;

        if self.count > 0 && self.first + rows > self.count {
            self.count - rows
        } else {
            self.first
        }
    }
}

#[derive(Default)]
struct Tracking {
    rows: HashMap<i32, u64>,
    carriers: HashMap<i32, u64>,
    lists: Vec<ListWindow>,
    next_list: usize,
}

static TRACKING: Mutex<Option<Tracking>> = Mutex::new(None);
static PROVIDER: Callback = Callback::new();
static POPOVER_PROVIDER: Callback = Callback::new();
static NEXT_MENU_ID: AtomicI32 = AtomicI32::new(FIRST_MENU_ID);

static NATIVE_ARRANGEMENT: Mutex<NativeArrangement> = Mutex::new(NativeArrangement {
    order: Vec::new(),
    hidden: Vec::new(),
});

static SEEN_NATIVE_ROWS: Mutex<Vec<NativeRow>> = Mutex::new(Vec::new());
const MAX_SEEN_NATIVE_ROWS: usize = 64;

struct NativeArrangement {
    order: Vec<Vec<u8>>,
    hidden: Vec<Vec<u8>>,
}

#[derive(Clone)]
pub struct NativeRow {
    pub action: String,
    pub label: String,
    pub icon: String,
}

pub fn set_native_arrangement(order: Vec<Vec<u8>>, hidden: Vec<Vec<u8>>) {
    let mut arrangement = NATIVE_ARRANGEMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    arrangement.order = order;
    arrangement.hidden = hidden;
}

pub fn seen_native_rows() -> Vec<NativeRow> {
    SEEN_NATIVE_ROWS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn with_tracking<T>(work: impl FnOnce(&mut Tracking) -> T) -> Option<T> {
    let mut tracking = TRACKING.lock().ok()?;

    Some(work(tracking.get_or_insert_with(Tracking::default)))
}

pub fn message_of_identifier(identifier: &[u8]) -> u64 {
    MESSAGE_PREFIXES
        .iter()
        .find_map(|prefix| prefixed(identifier, prefix))
        .unwrap_or(0)
}

pub fn is_message_boundary(identifier: &[u8]) -> bool {
    identifier == b"message-row" || identifier.starts_with(b"message.content:")
}

pub fn astral_wire_set_message_menu_provider(provider: Option<MenuProvider>) {
    PROVIDER.set(provider);
}

pub fn astral_wire_set_popover_menu_provider(provider: Option<PopoverProvider>) {
    POPOVER_PROVIDER.set(provider);
}

pub fn astral_wire_message_for_node(node: i32) -> u64 {
    with_tracking(|tracking| {
        row_above(tracking, node, crate::children::wire_discord_parent)
            .map_or(0, |row| tracking.rows[&row])
    })
    .unwrap_or(0)
}

fn row_above(tracking: &Tracking, node: i32, parent: impl Fn(i32) -> i32) -> Option<i32> {
    core::iter::successors(Some(node), |node| Some(parent(*node)))
        .take(MAX_ROW_DEPTH)
        .take_while(|node| *node != 0)
        .find(|node| tracking.rows.contains_key(node))
}

fn number_at(bytes: &[u8], span: &Span, wanted: u16) -> Option<i64> {
    let (mut cursor, count) = property_cursor(bytes, span);

    for _ in 0..count {
        if cursor.failed() {
            break;
        }

        let property = cursor.read16();
        let tag = cursor.read8();

        if property != wanted {
            cursor.skip_value(tag, 0);
            continue;
        }

        return match Tag::parse(tag) {
            Some(Tag::Int) => {
                let value = cursor.read32() as i32;
                (!cursor.failed()).then_some(i64::from(value))
            }
            Some(Tag::Long) => Some(i64::from_le_bytes(cursor.take(8)?.try_into().ok()?)),
            Some(Tag::Double) => Some(f64::from_le_bytes(cursor.take(8)?.try_into().ok()?) as i64),
            _ => None,
        };
    }

    None
}

fn window_index(tracking: &mut Tracking, bytes: &[u8], span: &Span) -> Option<usize> {
    let existing = tracking
        .lists
        .iter()
        .position(|window| window.list == span.id);

    if span.op == Op::Update || span.op == Op::SetChildren {
        return existing;
    }

    if span.op != Op::Create || !type_is(bytes, span, b"list") {
        return None;
    }

    if existing.is_some() {
        return existing;
    }

    let window = ListWindow {
        list: span.id,
        ..ListWindow::default()
    };

    let slot = tracking.next_list % MAX_LISTS;
    tracking.next_list += 1;

    if slot < tracking.lists.len() {
        tracking.lists[slot] = window;
    } else {
        tracking.lists.push(window);
    }

    Some(slot.min(tracking.lists.len() - 1))
}

fn track_list_window(tracking: &mut Tracking, bytes: &[u8], span: &Span) {
    let properties = properties::current();

    let Some(index) = window_index(tracking, bytes, span) else {
        return;
    };

    let window = &mut tracking.lists[index];

    if span.op == Op::SetChildren {
        window.rows = (0..span.child_count.min(MAX_LIST_ROWS))
            .map(|position| child(bytes, span, position))
            .collect();
        return;
    }

    if let Some(first) = number_at(bytes, span, properties.first) {
        window.first = first;
    }

    if let Some(count) = number_at(bytes, span, properties.count) {
        window.count = count;
    }
}

pub unsafe fn wire_row_of_message(message: u64, list: *mut i32, index: *mut i64) -> c_int {
    let found = with_tracking(|tracking| {
        tracking
            .lists
            .iter()
            .filter(|window| window.list != 0)
            .find_map(|window| {
                let position = window
                    .rows
                    .iter()
                    .position(|row| tracking.rows.get(row) == Some(&message))?;
                Some((window.list, window.start() + position as i64))
            })
    })
    .flatten();

    let Some((found_list, found_index)) = found else {
        return 0;
    };

    if list.is_null() || index.is_null() {
        return 0;
    }

    unsafe {
        *list = found_list;
        *index = found_index;
    }

    1
}

fn message_for_row(tracking: &Tracking, list: i32, index: i64) -> u64 {
    let Some(window) = tracking.lists.iter().find(|window| window.list == list) else {
        return 0;
    };

    let start = window.start();

    if index < start {
        return 0;
    }

    window
        .rows
        .get((index - start) as usize)
        .and_then(|row| tracking.rows.get(row))
        .copied()
        .unwrap_or(0)
}

pub fn astral_wire_message_for_row(list: i32, index: i64) -> u64 {
    with_tracking(|tracking| message_for_row(tracking, list, index)).unwrap_or(0)
}

struct Batch<'a> {
    bytes: *const u8,
    spans: &'a [Span],
}

impl Batch<'_> {
    fn list(&self, id: i32) -> Option<(&Span, &[u8])> {
        let list = unsafe {
            wire_child_list(self.bytes, self.spans.as_ptr(), self.spans.len(), id).as_ref()
        }?;

        Some((list, batch_of(self.bytes, list)))
    }

    fn children(&self, id: i32) -> Vec<i32> {
        self.list(id)
            .map(|(list, data)| {
                (0..list.child_count)
                    .map(|position| child(data, list, position))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn creation(&self, id: i32) -> Option<(&Span, &[u8])> {
        let creation =
            unsafe { wire_creation(self.spans.as_ptr(), self.spans.len(), id).as_ref() }?;

        Some((creation, batch_of(self.bytes, creation)))
    }

    fn parent(&self, id: i32) -> i32 {
        unsafe { wire_parent_of(self.bytes, self.spans.as_ptr(), self.spans.len(), id) }
    }

    fn identifier(&self, id: i32) -> Option<&[u8]> {
        let (creation, data) = self.creation(id)?;

        find_string(data, creation, properties::current().accessibility_id)
    }

    fn is_type(&self, id: i32, kind: &[u8]) -> bool {
        self.creation(id)
            .is_some_and(|(creation, data)| type_is(data, creation, kind))
    }
}

fn subtree(batch: &Batch, root: i32) -> Vec<i32> {
    let mut nodes = vec![root];
    let mut cursor = 0;

    while cursor < nodes.len() && nodes.len() < MAX_SUBTREE {
        let children = batch.children(nodes[cursor]);
        cursor += 1;

        for id in children {
            if nodes.len() >= MAX_SUBTREE {
                break;
            }

            nodes.push(id);
        }
    }

    nodes
}

pub unsafe fn wire_track_message_nodes(bytes: *const u8, pointer: *const Span, count: usize) {
    let batch = Batch {
        bytes,
        spans: spans_of(pointer, count),
    };

    with_tracking(|tracking| {
        for span in batch.spans {
            track_list_window(tracking, batch_of(bytes, span), span);

            if span.op == Op::Remove {
                forget(tracking, span.id);
            }
        }

        for span in batch.spans {
            track_row(tracking, batch_of(bytes, span), span);
        }

        for span in batch.spans {
            track_carrier(tracking, &batch, span);
        }
    });
}

fn forget(tracking: &mut Tracking, node: i32) {
    tracking.rows.remove(&node);
    tracking.carriers.remove(&node);

    for window in &mut tracking.lists {
        if window.list == node {
            *window = ListWindow::default();
        }
    }
}

fn forget_oldest_half(tracking: &mut Tracking) {
    let mut rows: Vec<i32> = tracking.rows.keys().copied().collect();
    let (_, middle, _) = rows.select_nth_unstable(MESSAGE_ROW_CAPACITY / 2);
    let oldest_kept = *middle;
    tracking.rows.retain(|row, _| *row >= oldest_kept);
    tracking.carriers.retain(|node, _| *node >= oldest_kept);
}

fn track_row(tracking: &mut Tracking, bytes: &[u8], span: &Span) {
    if span.op != Op::Create
        || find_string(bytes, span, properties::current().accessibility_id) != Some(b"message-row")
    {
        return;
    }

    if tracking.rows.len() >= MESSAGE_ROW_CAPACITY {
        forget_oldest_half(tracking);
    }

    tracking.rows.insert(span.id, 0);
}

/// Discord reuses a row for another message by changing the identifiers inside it.
fn track_carrier(tracking: &mut Tracking, batch: &Batch, span: &Span) {
    if span.op != Op::Create && span.op != Op::Update {
        return;
    }

    let bytes = batch_of(batch.bytes, span);

    let Some(identifier) = find_string(bytes, span, properties::current().accessibility_id) else {
        return;
    };

    let message = message_of_identifier(identifier);

    let previous = if message == 0 {
        tracking.carriers.remove(&span.id)
    } else {
        tracking.carriers.insert(span.id, message)
    };

    if message == 0 && previous.is_none() {
        return;
    }

    let parent = |node| match batch.parent(node) {
        0 => crate::children::wire_discord_parent(node),
        parent => parent,
    };

    let Some(row) = row_above(tracking, span.id, parent) else {
        return;
    };

    if message != 0 || tracking.rows.get(&row).copied() == previous {
        tracking.rows.insert(row, message);
    }
}

fn menu_id() -> i32 {
    let id = NEXT_MENU_ID.fetch_add(1, Ordering::Relaxed);

    if id + 1 >= FIRST_MENU_ID + MENU_ID_RANGE {
        NEXT_MENU_ID.store(FIRST_MENU_ID, Ordering::Relaxed);
    }

    id
}

fn is_action_row(bytes: &[u8], span: &Span) -> bool {
    if span.op != Op::Create {
        return false;
    }

    let Some(identifier) = find_string(bytes, span, properties::current().accessibility_id) else {
        return false;
    };

    let Some(action) = identifier.strip_prefix(ACTION_PREFIX) else {
        return false;
    };

    !action.is_empty()
        && !SKIPPED_ACTIONS
            .iter()
            .any(|skipped| action.starts_with(skipped))
}

fn clone_node(out: &mut Out, batch: &Batch, source: i32, changes: &[Change]) -> i32 {
    let Some((creation, data)) = (source != 0).then(|| batch.creation(source)).flatten() else {
        return 0;
    };

    let id = menu_id();
    clone_creation(out, data, creation, id, changes);

    id
}

fn put_children(out: &mut Out, parent: i32, children: &[i32]) {
    out.put_children(parent, children);
}

fn clone_tree(out: &mut Out, batch: &Batch, source: i32, depth: u32) -> i32 {
    let id = clone_node(out, batch, source, &[]);

    if id == 0 || depth >= 4 {
        return id;
    }

    let children: Vec<i32> = batch
        .children(source)
        .into_iter()
        .take(16)
        .map(|id| clone_tree(out, batch, id, depth + 1))
        .filter(|id| *id != 0)
        .collect();

    if !children.is_empty() {
        put_children(out, id, &children);
    }

    id
}

fn entry_text(text: &[c_char]) -> Vec<u8> {
    let length = text
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(text.len());

    text[..length].iter().map(|byte| *byte as u8).collect()
}

fn build_row(
    out: &mut Out,
    batch: &Batch,
    template: i32,
    entry: &AstralMenuEntry,
    first: bool,
) -> i32 {
    let properties = properties::current();

    let Some(content) = batch.children(template).first().copied() else {
        return 0;
    };

    let parts = batch.children(content);

    if parts.len() < 2 {
        return 0;
    }

    let icon = parts[0];

    let label = unsafe {
        wire_first_of_type(
            batch.bytes,
            batch.spans.as_ptr(),
            batch.spans.len(),
            parts[1],
            c"text".as_ptr(),
            LABEL_DEPTH,
        )
    };

    let (action, title, image) = (
        entry_text(&entry.action_id),
        entry_text(&entry.label),
        entry_text(&entry.icon),
    );

    let corner = |property: u16| {
        if first {
            Change::number(property, 12.0)
        } else {
            Change::drop(property)
        }
    };

    let row_changes = [
        Change::text(properties.accessibility_id, &action),
        Change::text(properties.accessibility_label, &title),
        corner(properties.radius_top_left),
        corner(properties.radius_top_right),
        Change::drop(properties.radius_bottom_left),
        Change::drop(properties.radius_bottom_right),
    ];

    let icon_changes = if image.is_empty() {
        Vec::new()
    } else {
        vec![Change::text(properties.uri, &image)]
    };

    let row = clone_node(out, batch, template, &row_changes);
    let row_content = clone_node(out, batch, content, &[]);
    let row_icon = clone_node(out, batch, icon, &icon_changes);
    let row_label = clone_node(out, batch, label, &[Change::text(properties.text, &title)]);

    if row == 0 || row_content == 0 || row_icon == 0 || row_label == 0 {
        return 0;
    }

    put_children(out, row, &[row_content]);
    put_children(out, row_content, &[row_icon, row_label]);

    row
}

fn action_row(batch: &Batch, wanted: &[u8]) -> Option<i32> {
    batch.spans.iter().find_map(|span| {
        let data = batch_of(batch.bytes, span);
        (is_action_row(data, span)
            && find_string(data, span, properties::current().accessibility_id) == Some(wanted))
        .then_some(span.id)
    })
}

fn template_row(batch: &Batch) -> i32 {
    let mut fallback = 0;

    for span in batch.spans {
        let data = batch_of(batch.bytes, span);

        if !is_action_row(data, span) {
            continue;
        }

        let identifier = find_string(data, span, properties::current().accessibility_id);

        if identifier == Some(b"message.actions.copy_text") {
            return span.id;
        }

        if fallback == 0 && identifier != Some(b"message.actions.delete") {
            fallback = span.id;
        }
    }

    fallback
}

fn separator_in(batch: &Batch, children: &[i32]) -> i32 {
    children
        .iter()
        .copied()
        .find(|id| is_separator(batch, *id))
        .unwrap_or(0)
}

fn native_action<'a>(batch: &'a Batch, id: i32) -> Option<&'a [u8]> {
    let (creation, data) = batch.creation(id)?;

    if !is_action_row(data, creation) {
        return None;
    }

    find_string(data, creation, properties::current().accessibility_id)?.strip_prefix(ACTION_PREFIX)
}

fn native_label(batch: &Batch, row: i32) -> Vec<u8> {
    let properties = properties::current();

    if let Some((creation, data)) = batch.creation(row)
        && let Some(label) = find_string(data, creation, properties.accessibility_label)
        && !label.is_empty()
    {
        return label.to_vec();
    }

    subtree(batch, row)
        .into_iter()
        .find_map(|id| {
            let (creation, data) = batch.creation(id)?;
            type_is(data, creation, b"text")
                .then(|| find_string(data, creation, properties.text))
                .flatten()
                .map(<[u8]>::to_vec)
        })
        .unwrap_or_default()
}

fn native_icon(batch: &Batch, row: i32) -> Vec<u8> {
    let properties = properties::current();

    subtree(batch, row)
        .into_iter()
        .find_map(|id| {
            let (creation, data) = batch.creation(id)?;
            type_is(data, creation, b"image")
                .then(|| find_string(data, creation, properties.uri))
                .flatten()
                .map(<[u8]>::to_vec)
        })
        .unwrap_or_default()
}

fn note_native_rows(batch: &Batch, rows: &[(i32, Vec<u8>)]) {
    let mut seen = SEEN_NATIVE_ROWS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    for (row, action) in rows {
        let action = String::from_utf8_lossy(action).into_owned();

        let label = String::from_utf8_lossy(&native_label(batch, *row)).into_owned();

        if label.is_empty() {
            continue;
        }

        if let Some(known) = seen.iter_mut().find(|known| known.action == action) {
            known.label = label;
            continue;
        }

        if seen.len() >= MAX_SEEN_NATIVE_ROWS {
            continue;
        }

        seen.push(NativeRow {
            action,
            label,
            icon: String::from_utf8_lossy(&native_icon(batch, *row)).into_owned(),
        });
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Corners([f64; 4]);

fn corners_of(batch: &Batch, row: i32) -> Corners {
    let properties = properties::current();

    let Some((creation, data)) = batch.creation(row) else {
        return Corners([0.0; 4]);
    };

    let uniform = number_at(data, creation, properties.radius).map_or(0.0, |radius| radius as f64);

    let corner =
        |property: u16| number_at(data, creation, property).map_or(uniform, |radius| radius as f64);

    Corners([
        corner(properties.radius_top_left),
        corner(properties.radius_top_right),
        corner(properties.radius_bottom_left),
        corner(properties.radius_bottom_right),
    ])
}

fn put_corners(out: &mut Out, row: i32, corners: Corners) {
    let properties = properties::current();
    out.update(row, 5);
    out.prop_number(properties.radius, 0.0);
    out.prop_number(properties.radius_top_left, corners.0[0]);
    out.prop_number(properties.radius_top_right, corners.0[1]);
    out.prop_number(properties.radius_bottom_left, corners.0[2]);
    out.prop_number(properties.radius_bottom_right, corners.0[3]);
}

fn slot_corners(first: Corners, last: Corners, index: usize, count: usize) -> Corners {
    let top = if index == 0 { first.0 } else { [0.0; 4] };
    let bottom = if index + 1 == count { last.0 } else { [0.0; 4] };

    Corners([top[0], top[1], bottom[2], bottom[3]])
}

fn group_breaks(batch: &Batch, children: &[i32]) -> Vec<i32> {
    let rounded = |row: Option<&i32>, corners: [usize; 2]| {
        row.is_some_and(|row| {
            let radii = corners_of(batch, *row).0;
            corners.iter().any(|corner| radii[*corner] > 0.0)
        })
    };

    let is_row = |id: &&i32| native_action(batch, **id).is_some();

    children
        .iter()
        .enumerate()
        .filter(|(index, id)| {
            is_separator(batch, **id)
                && rounded(children[..*index].iter().rev().find(is_row), [2, 3])
                && rounded(children[index + 1..].iter().find(is_row), [0, 1])
        })
        .map(|(_, id)| *id)
        .collect()
}

fn sections(batch: &Batch, children: &[i32], breaks: &[i32]) -> Vec<Vec<i32>> {
    let mut found: Vec<Vec<i32>> = vec![Vec::new()];

    for &id in children {
        if native_action(batch, id).is_some() {
            found.last_mut().unwrap_or(&mut Vec::new()).push(id);
        } else if breaks.contains(&id) && found.last().is_some_and(|section| !section.is_empty()) {
            found.push(Vec::new());
        }
    }

    found.retain(|section| !section.is_empty());
    found
}

fn is_separator(batch: &Batch, id: i32) -> bool {
    batch.identifier(id).is_none_or(<[u8]>::is_empty) && batch.creation(id).is_some()
}

fn without_hidden(batch: &Batch, children: &[i32], hidden: &[Vec<u8>], breaks: &[i32]) -> Vec<i32> {
    let visible = children.iter().copied().filter(|&id| {
        native_action(batch, id).is_none_or(|action| !hidden.iter().any(|name| name == action))
    });
    let mut kept: Vec<i32> = Vec::with_capacity(children.len());

    for id in visible {
        let follows_separator = kept.last().is_none_or(|last| is_separator(batch, *last));

        if is_separator(batch, id) && follows_separator {
            if breaks.contains(&id)
                && let Some(last) = kept.last_mut()
            {
                *last = id;
            }

            continue;
        }

        kept.push(id);
    }

    if kept.last().is_some_and(|last| is_separator(batch, *last)) {
        kept.pop();
    }

    kept
}

fn arranged_group(out: &mut Out, batch: &Batch, children: &[i32]) -> Option<Vec<i32>> {
    let arrangement = NATIVE_ARRANGEMENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    if arrangement.order.is_empty() && arrangement.hidden.is_empty() {
        return None;
    }

    let breaks = group_breaks(batch, children);
    let mut kept = without_hidden(batch, children, &arrangement.hidden, &breaks);

    let rank = |id: i32| {
        let action = native_action(batch, id)?;
        arrangement.order.iter().position(|name| name == action)
    };

    let ranked_slots: Vec<usize> = (0..kept.len())
        .filter(|index| rank(kept[*index]).is_some())
        .collect();
    let mut ranked: Vec<i32> = ranked_slots.iter().map(|index| kept[*index]).collect();
    ranked.sort_by_key(|id| rank(*id));

    for (slot, id) in ranked_slots.iter().zip(ranked) {
        kept[*slot] = id;
    }

    if kept == children {
        return None;
    }

    let Some(template) = sections(batch, children, &breaks).into_iter().next() else {
        return Some(kept);
    };

    let first = corners_of(batch, template[0]);
    let last = corners_of(batch, template[template.len() - 1]);

    for section in sections(batch, &kept, &breaks) {
        for (index, row) in section.iter().enumerate() {
            let wanted = slot_corners(first, last, index, section.len());

            if corners_of(batch, *row) != wanted {
                put_corners(out, *row, wanted);
            }
        }
    }

    Some(kept)
}

fn empty_entries() -> Vec<AstralMenuEntry> {
    (0..MAX_ENTRIES)
        .map(|_| AstralMenuEntry {
            action_id: [0; 64],
            label: [0; 256],
            icon: [0; 160],
            after: [0; 160],
            danger: 0,
            before_delete: 0,
        })
        .collect()
}

fn menu_entries() -> Vec<AstralMenuEntry> {
    let Some(provider) = PROVIDER.get::<MenuProvider>() else {
        return Vec::new();
    };

    let mut entries = empty_entries();
    let count = unsafe { provider(entries.as_mut_ptr(), MAX_ENTRIES) }.min(MAX_ENTRIES);
    entries.truncate(count);

    entries
}

fn popover_entries(title: &[u8]) -> Vec<AstralMenuEntry> {
    let Some(provider) = POPOVER_PROVIDER.get::<PopoverProvider>() else {
        return Vec::new();
    };

    let Ok(title) = std::ffi::CString::new(title) else {
        return Vec::new();
    };

    let mut entries = empty_entries();
    let count =
        unsafe { provider(title.as_ptr(), entries.as_mut_ptr(), MAX_ENTRIES) }.min(MAX_ENTRIES);
    entries.truncate(count);

    entries
}

fn popover_row(out: &mut Out, batch: &Batch, template: i32, entry: &AstralMenuEntry) -> i32 {
    let properties = properties::current();
    let parts = batch.children(template);

    let [icon, column] = parts.as_slice() else {
        return 0;
    };

    let Some(label) = batch.children(*column).first().copied() else {
        return 0;
    };

    let (action, title, image) = (
        entry_text(&entry.action_id),
        entry_text(&entry.label),
        entry_text(&entry.icon),
    );
    let row = clone_node(
        out,
        batch,
        template,
        &[
            Change::text(properties.accessibility_id, &action),
            Change::text(properties.accessibility_label, &title),
        ],
    );

    let icon_changes = if image.is_empty() {
        Vec::new()
    } else {
        vec![Change::text(properties.uri, &image)]
    };

    let row_icon = clone_node(out, batch, *icon, &icon_changes);
    let row_column = clone_node(out, batch, *column, &[]);
    let row_label = clone_node(out, batch, label, &[Change::text(properties.text, &title)]);

    if row == 0 || row_icon == 0 || row_column == 0 || row_label == 0 {
        return 0;
    }

    put_children(out, row_column, &[row_label]);
    put_children(out, row, &[row_icon, row_column]);

    row
}

fn popover_title_and_list(batch: &Batch, bytes: *const u8) -> Option<(Vec<u8>, i32)> {
    let properties = properties::current();
    let titled = batch.spans.iter().find(|span| {
        span.op == Op::Create
            && find_string(batch_of(bytes, span), span, properties.accessibility_id)
                == Some(POPOVER_TITLE)
    });

    if let Some(span) = titled {
        let title = find_string(batch_of(bytes, span), span, properties.text).unwrap_or_default();
        return Some((title.to_vec(), batch.parent(span.id)));
    }

    let user = super::insert::profile_user();

    if user == 0 {
        return None;
    }

    let first_row = batch.spans.iter().find(|span| {
        span.op == Op::Create && batch.identifier(span.id) == Some(POPOVER_FIRST_ROW)
    })?;

    Some((profile_menu_title(user), batch.parent(first_row.id)))
}

fn profile_menu_title(user: u64) -> Vec<u8> {
    let mut title = PROFILE_MENU_TITLE_PREFIX.to_vec();
    title.extend_from_slice(user.to_string().as_bytes());
    title
}

pub unsafe fn wire_popover_menu(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    if POPOVER_PROVIDER.get::<PopoverProvider>().is_none() {
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let batch = Batch {
        bytes,
        spans: spans_of(pointer, count),
    };

    let Some((title, list)) = popover_title_and_list(&batch, bytes) else {
        return;
    };

    let title = title.as_slice();
    let children = batch.children(list);
    let template = [POPOVER_MIDDLE_ROW, POPOVER_FIRST_ROW]
        .iter()
        .find_map(|wanted| {
            children
                .iter()
                .copied()
                .find(|id| batch.identifier(*id) == Some(*wanted))
        });
    let Some(template) = template else { return };

    let Some(first_row) = children.iter().position(|id| {
        batch
            .identifier(*id)
            .is_some_and(|id| id.starts_with(POPOVER_ROW_PREFIX))
    }) else {
        return;
    };

    let entries = popover_entries(title);

    if entries.is_empty() {
        return;
    }

    let mut update = Out::default();
    let rows: Vec<i32> = entries
        .iter()
        .map(|entry| popover_row(&mut update, &batch, template, entry))
        .take_while(|row| *row != 0)
        .collect();

    if update.failed != 0 || rows.is_empty() {
        update.discard();
        return;
    }

    let mut ordered = children[..first_row].to_vec();
    ordered.extend(rows);
    ordered.extend_from_slice(&children[first_row..]);
    put_children(&mut update, list, &ordered);

    if *changed == 0 {
        out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
    }

    *changed = 1;
    out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    update.discard();
}

fn clone_row_tree(
    out: &mut Out,
    batch: &Batch,
    node: i32,
    entry: &AstralMenuEntry,
    extra: &[Change],
    depth: u32,
) -> i32 {
    let properties = properties::current();
    let (action, title, image) = (
        entry_text(&entry.action_id),
        entry_text(&entry.label),
        entry_text(&entry.icon),
    );
    let mut changes = Vec::new();

    if depth == 0 {
        changes.extend_from_slice(extra);
    }

    if batch.identifier(node).is_some() {
        changes.push(Change::text(properties.accessibility_id, &action));
        changes.push(Change::text(properties.accessibility_label, &title));
    }

    if batch.is_type(node, b"text") {
        changes.push(Change::text(properties.text, &title));
    }

    if batch.is_type(node, b"image") && !image.is_empty() {
        changes.push(Change::text(properties.uri, &image));
    }

    let cloned = clone_node(out, batch, node, &changes);

    if cloned == 0 || depth >= ROW_CLONE_DEPTH {
        return cloned;
    }

    let children: Vec<i32> = batch
        .children(node)
        .iter()
        .map(|child| clone_row_tree(out, batch, *child, entry, &[], depth + 1))
        .collect();

    if children.contains(&0) {
        return 0;
    }

    if !children.is_empty() {
        put_children(out, cloned, &children);
    }

    cloned
}

fn channel_sheet_title(channel: u64, guild: &[u8]) -> Vec<u8> {
    let mut title = CHANNEL_SHEET_TITLE_PREFIX.to_vec();
    title.extend_from_slice(channel.to_string().as_bytes());

    if !guild.is_empty() {
        title.push(b':');
        title.extend_from_slice(guild);
    }

    title
}

fn sheet_guild(batch: &Batch) -> Vec<u8> {
    let properties = properties::current();

    batch
        .spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .find_map(|span| {
            let uri = find_string(batch_of(batch.bytes, span), span, properties.uri)?;
            let rest = uri.split(|byte| *byte == b'?').next()?;
            let start = astral_base::bytes::find(rest, b"/icons/")? + 7;
            let id: Vec<u8> = rest[start..]
                .iter()
                .copied()
                .take_while(u8::is_ascii_digit)
                .collect();
            (!id.is_empty()).then_some(id)
        })
        .unwrap_or_default()
}

fn bottom_corners(batch: &Batch, row: i32) -> Vec<(u16, f64)> {
    let properties = properties::current();

    let Some((creation, data)) = batch.creation(row) else {
        return Vec::new();
    };

    [
        properties.radius_bottom_left,
        properties.radius_bottom_right,
    ]
    .into_iter()
    .filter_map(|property| {
        number_at(data, creation, property).map(|value| (property, value as f64))
    })
    .collect()
}

/// The row an addon's rows follow. Its text is translated and "Copy Channel ID" needs developer mode, so
/// the sheet of a held row is also known by its icons.
fn channel_sheet_anchor(batch: &Batch) -> Option<i32> {
    let created = || batch.spans.iter().filter(|span| span.op == Op::Create);

    if let Some(row) =
        created().find(|span| batch.identifier(span.id) == Some(CHANNEL_SHEET_ANCHOR))
    {
        return Some(row.id);
    }

    if !super::ids::channel_row_pressed_last()
        || !created().any(|span| batch.is_type(span.id, b"sheet"))
    {
        return None;
    }

    CHANNEL_SHEET_ANCHOR_ICONS
        .iter()
        .find_map(|icon| rows_with_icon(batch, |shown| shown == *icon).next())
}

/// The rows that show an icon Discord drew, found by their accessibility ids.
fn rows_with_icon<'a>(
    batch: &'a Batch,
    is_wanted: impl Fn(&[u8]) -> bool + 'a,
) -> impl Iterator<Item = i32> + 'a {
    let uri = properties::current().uri;

    batch
        .spans
        .iter()
        .filter(|span| span.op == Op::Create)
        .filter(move |span| {
            find_string(batch_of(batch.bytes, span), span, uri).is_some_and(&is_wanted)
        })
        .filter_map(|image| {
            std::iter::successors(Some(image.id), |node| Some(batch.parent(*node)))
                .take(ROW_CLONE_DEPTH as usize)
                .take_while(|node| *node != 0)
                .find(|node| batch.identifier(*node).is_some())
        })
}

/// The variant Discord shows once a row is switched on, such as `ic_mana_pin_upright_slash` for `ic_mana_pin`.
fn is_variant(shown: &[u8], wanted: &[u8]) -> bool {
    shown
        .strip_prefix(wanted)
        .is_some_and(|rest| rest.starts_with(b"_"))
}

/// Whether a row has a label, unlike a button of the sheet's header.
fn is_labelled(batch: &Batch, row: i32) -> bool {
    let mut nodes = vec![row];

    for _ in 0..ROW_CLONE_DEPTH {
        if nodes.iter().any(|node| batch.is_type(*node, b"text")) {
            return true;
        }

        nodes = nodes
            .iter()
            .flat_map(|node| batch.children(*node))
            .collect();
    }

    false
}

/// The row an entry asks to follow, when one of the cards beside the anchor's has it.
fn row_before(batch: &Batch, anchor: i32, entry: &AstralMenuEntry) -> Option<i32> {
    let wanted = entry_text(&entry.after);

    if wanted.is_empty() {
        return None;
    }

    let cards = batch.parent(batch.parent(anchor));
    let in_a_card = |row: &i32| {
        let card = batch.parent(*row);

        card != 0
            && batch.parent(card) == cards
            && batch.children(card).contains(row)
            && is_labelled(batch, *row)
    };

    rows_with_icon(batch, |shown| shown == wanted)
        .find(in_a_card)
        .or_else(|| rows_with_icon(batch, |shown| is_variant(shown, &wanted)).find(in_a_card))
}

/// The line above the row, or one from another card when the row has a card of its own.
fn row_separator(batch: &Batch, group: i32, position: usize) -> Option<i32> {
    let is_line = |id: i32| batch.identifier(id).is_none();

    if let Some(above) = position.checked_sub(1) {
        return batch
            .children(group)
            .get(above)
            .copied()
            .filter(|id| is_line(*id));
    }

    batch
        .children(batch.parent(group))
        .into_iter()
        .find_map(|card| {
            batch.children(card).windows(3).find_map(|rows| {
                (!is_line(rows[0]) && is_line(rows[1]) && !is_line(rows[2])).then_some(rows[1])
            })
        })
}

pub unsafe fn wire_channel_sheet(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    if POPOVER_PROVIDER.get::<PopoverProvider>().is_none() {
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let batch = Batch {
        bytes,
        spans: spans_of(pointer, count),
    };

    let Some(anchor) = channel_sheet_anchor(&batch) else {
        return;
    };

    let channel = super::ids::pressed_channel();

    if channel == 0 {
        return;
    }

    let entries = popover_entries(&channel_sheet_title(channel, &sheet_guild(&batch)));

    if entries.is_empty() {
        return;
    }

    let mut placed: Vec<(i32, Vec<&AstralMenuEntry>)> = Vec::new();
    let mut last = Vec::new();

    for entry in &entries {
        match row_before(&batch, anchor, entry).filter(|row| *row != anchor) {
            Some(above) => match placed.iter_mut().find(|(row, _)| *row == above) {
                Some((_, following)) => following.push(entry),
                None => placed.push((above, vec![entry])),
            },
            None => last.push(entry),
        }
    }

    let mut update = Out::default();
    let mut groups: Vec<(i32, Vec<i32>)> = Vec::new();

    for (above, following) in placed {
        let added = follow_row(&mut update, &batch, above, &following, &mut groups);
        last.extend(&following[added..]);
    }

    follow_row(&mut update, &batch, anchor, &last, &mut groups);

    for (group, children) in &groups {
        put_children(&mut update, *group, children);
    }

    if update.failed != 0 || groups.is_empty() {
        update.discard();
        return;
    }

    if *changed == 0 {
        out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
    }

    *changed = 1;
    out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    update.discard();
}

/// Writes the entries as rows under `anchor`, notes the children its card ends up with, and answers how many of
/// the entries it could write.
fn follow_row(
    out: &mut Out,
    batch: &Batch,
    anchor: i32,
    entries: &[&AstralMenuEntry],
    groups: &mut Vec<(i32, Vec<i32>)>,
) -> usize {
    let properties = properties::current();
    let group = batch.parent(anchor);

    let Some(position) = batch.children(group).iter().position(|id| *id == anchor) else {
        return 0;
    };

    let separator = row_separator(batch, group, position);
    let alone = uniform_radius(batch, anchor);
    let corners = alone.map_or_else(
        || bottom_corners(batch, anchor),
        |radius| {
            vec![
                (properties.radius_bottom_left, radius as f64),
                (properties.radius_bottom_right, radius as f64),
            ]
        },
    );
    let squared: Vec<Change> = corners
        .iter()
        .map(|(property, _)| Change::drop(*property))
        .chain([Change::drop(properties.radius)])
        .collect();
    let rounded: Vec<Change> = corners
        .iter()
        .map(|(property, value)| Change::number(*property, *value))
        .chain([Change::drop(properties.radius)])
        .collect();
    let mut rows = Vec::new();
    let mut added = 0;
    let mut written = Out::default();
    let update = &mut written;

    for (index, entry) in entries.iter().enumerate() {
        if let Some(separator) = separator {
            let line = clone_node(update, batch, separator, &[]);
            let inner: Vec<i32> = batch
                .children(separator)
                .iter()
                .map(|child| clone_node(update, batch, *child, &[]))
                .collect();

            if line != 0 && !inner.contains(&0) {
                if !inner.is_empty() {
                    put_children(update, line, &inner);
                }

                rows.push(line);
            }
        }

        let last = index + 1 == entries.len();
        let row = clone_row_tree(
            update,
            batch,
            anchor,
            entry,
            if last { &rounded } else { &squared },
            0,
        );

        if row == 0 {
            break;
        }

        rows.push(row);
        added += 1;
    }

    if added == 0 || update.failed != 0 {
        written.discard();
        return 0;
    }

    if let Some(radius) = alone {
        square_corners(
            update,
            anchor,
            radius,
            [
                properties.radius_bottom_left,
                properties.radius_bottom_right,
            ],
        );
    } else if !corners.is_empty() {
        update.update(anchor, corners.len() as u16);

        for (property, _) in &corners {
            update.prop_unset(*property);
        }
    }

    let known = groups.iter().position(|(id, _)| *id == group);
    let at = known.unwrap_or_else(|| {
        groups.push((group, batch.children(group)));
        groups.len() - 1
    });
    let children = &mut groups[at].1;

    if let Some(row) = children.iter().position(|id| *id == anchor) {
        children.splice(row + 1..row + 1, rows);
    }

    out.put(written.written());
    written.discard();

    added
}

fn uniform_radius(batch: &Batch, node: i32) -> Option<i64> {
    batch
        .creation(node)
        .and_then(|(creation, data)| number_at(data, creation, properties::current().radius))
        .filter(|radius| *radius > 0)
}

/// Squares two corners of a node that was given one radius for all four.
fn square_corners(out: &mut Out, node: i32, radius: i64, squared: [u16; 2]) {
    let properties = properties::current();
    out.update(node, 5);
    out.prop_number(properties.radius, 0.0);

    for corner in [
        properties.radius_top_left,
        properties.radius_top_right,
        properties.radius_bottom_left,
        properties.radius_bottom_right,
    ] {
        let kept = if squared.contains(&corner) {
            0.0
        } else {
            radius as f64
        };
        out.prop_number(corner, kept);
    }
}

fn square_top_corners(out: &mut Out, batch: &Batch, node: i32) {
    let properties = properties::current();

    match uniform_radius(batch, node) {
        Some(radius) => square_corners(
            out,
            node,
            radius,
            [properties.radius_top_left, properties.radius_top_right],
        ),
        None => {
            out.update(node, 2);
            out.prop_number(properties.radius_top_left, 0.0);
            out.prop_number(properties.radius_top_right, 0.0);
        }
    }
}

pub unsafe fn wire_message_menu(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    if PROVIDER.get::<MenuProvider>().is_none() {
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let batch = Batch {
        bytes,
        spans: spans_of(pointer, count),
    };

    let template = template_row(&batch);
    let delete = action_row(&batch, b"message.actions.delete");
    let danger_template = delete.unwrap_or(template);
    let group = batch
        .spans
        .iter()
        .find(|span| is_action_row(batch_of(bytes, span), span))
        .map_or(0, |span| batch.parent(span.id));

    if template == 0
        || group == 0
        || batch.children(group).is_empty()
        || batch.children(group).len() > MAX_GROUP_CHILDREN as usize
    {
        return;
    }

    let (lower, entries): (Vec<AstralMenuEntry>, Vec<AstralMenuEntry>) = menu_entries()
        .into_iter()
        .partition(|entry| entry.before_delete != 0);

    let native_rows: Vec<(i32, Vec<u8>)> = batch
        .spans
        .iter()
        .filter_map(|span| native_action(&batch, span.id).map(|action| (span.id, action.to_vec())))
        .collect();
    note_native_rows(&batch, &native_rows);

    let mut parents: Vec<i32> = Vec::new();

    for (row, _) in &native_rows {
        let parent = batch.parent(*row);

        if parent != 0 && !parents.contains(&parent) {
            parents.push(parent);
        }
    }

    let mut update = Out::default();
    let arranged: Vec<(i32, Vec<i32>)> = parents
        .into_iter()
        .filter_map(|parent| {
            arranged_group(&mut update, &batch, &batch.children(parent))
                .map(|children| (parent, children))
        })
        .collect();

    let children_of = |parent: i32| {
        arranged
            .iter()
            .find(|(known, _)| *known == parent)
            .map_or_else(|| batch.children(parent), |(_, children)| children.clone())
    };

    let group_children = children_of(group);

    let (lower, entries) = match delete {
        Some(_) => (lower, entries),
        None => (Vec::new(), entries.into_iter().chain(lower).collect()),
    };

    if entries.is_empty() && lower.is_empty() && arranged.is_empty() {
        update.discard();
        return;
    }

    let mut separator = separator_in(&batch, &batch.children(group));

    if separator == 0 {
        separator = separator_in(&batch, &batch.children(batch.parent(template)));
    }

    let rows_for = |update: &mut Out, entries: &[AstralMenuEntry], rounded_first: bool| {
        let mut rows = Vec::new();

        for (index, entry) in entries.iter().enumerate() {
            let source = if entry.danger != 0 {
                danger_template
            } else {
                template
            };

            let row = build_row(update, &batch, source, entry, rounded_first && index == 0);

            if row == 0 {
                break;
            }

            rows.push(row);

            let divider = if separator != 0 {
                clone_tree(update, &batch, separator, 0)
            } else {
                0
            };

            if divider != 0 {
                rows.push(divider);
            }
        }

        rows
    };

    let mut children = rows_for(&mut update, &entries, true);
    let placement = delete.filter(|_| !lower.is_empty()).and_then(|delete| {
        let parent = batch.parent(delete);
        let siblings = children_of(parent);
        let position = siblings.iter().position(|id| *id == delete)?;
        Some((parent, siblings, position))
    });
    let lower_rows = placement
        .as_ref()
        .map_or_else(Vec::new, |(parent, _, position)| {
            let opens_group = *position == 0 && !(*parent == group && !entries.is_empty());
            rows_for(&mut update, &lower, opens_group)
        });

    if update.failed != 0 || (children.is_empty() && lower_rows.is_empty() && arranged.is_empty()) {
        update.discard();
        return;
    }

    let mut squared = Vec::new();

    if !children.is_empty()
        && batch
            .identifier(group_children[0])
            .is_some_and(|identifier| !identifier.is_empty())
    {
        squared.push(group_children[0]);
    }

    let mut group_order = group_children.clone();
    let mut written: Vec<i32> = Vec::new();

    if let (Some((parent, siblings, position)), false) = (&placement, lower_rows.is_empty()) {
        if *position == 0 && !squared.contains(&siblings[0]) {
            squared.push(siblings[0]);
        }

        let mut ordered = siblings[..*position].to_vec();
        ordered.extend(&lower_rows);
        ordered.extend_from_slice(&siblings[*position..]);

        if *parent == group {
            group_order = ordered;
        } else {
            put_children(&mut update, *parent, &ordered);
            written.push(*parent);
        }
    }

    for node in squared {
        square_top_corners(&mut update, &batch, node);
    }

    if !children.is_empty() || group_order != batch.children(group) {
        children.extend(group_order);
        put_children(&mut update, group, &children);
        written.push(group);
    }

    for (parent, ordered) in &arranged {
        if !written.contains(parent) {
            put_children(&mut update, *parent, ordered);
        }
    }

    if *changed == 0 {
        out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
    }

    *changed = 1;
    out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    update.discard();
}
