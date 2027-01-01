use core::ffi::c_int;
use std::sync::{Mutex, PoisonError};

use super::children::{self, NodeRecord};
use super::cursor::Cursor;
use super::fast_map::HashMap;
use super::format::{Span, batch_of, child, property_cursor, spans_of};
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::properties::{self, property_named};
use super::tag::{Op, Tag};

const MAX_LISTS: usize = 16;
const MAX_ROWS: i32 = 1000;
const MAX_ROW_NODES: usize = 32;
const LIST: &str = "list";
const RANGE: &str = "range";
const START: &str = "start";
const END: &str = "end";
const ROW_EVENT: &str = "row";
const LIST_OFFSET: usize = 2;
const PAYLOAD_OFFSET: usize = 8;
const FIELDS_OFFSET: usize = PAYLOAD_OFFSET + 5;

/// The rows an addon wants first in the list that holds them, by the rest of their id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowOrder {
    pub prefix: String,
    pub keys: Vec<String>,
}

#[derive(Default)]
struct State {
    orders: Vec<RowOrder>,
    shown: HashMap<i32, Vec<i32>>,
    /// The rows each list last asked Discord for, so that an order given later can ask for more.
    ranges: HashMap<i32, Vec<u8>>,
    /// The lists that asked for more rows than the screen needs.
    wide: Vec<i32>,
    /// Whether a list holds rows an addon orders, until its rows change.
    holding: HashMap<i32, bool>,
    dirty: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> T {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);

    work(state.get_or_insert_with(State::default))
}

/// Whether the orders changed.
pub fn set_row_orders(orders: Vec<RowOrder>) -> bool {
    with_state(|state| {
        if state.orders == orders {
            return false;
        }

        state.orders = orders;
        state.holding.clear();
        state.dirty = true;

        true
    })
}

pub fn dirty() -> bool {
    with_state(|state| state.dirty)
}

/// The rest of the id a row, or the first element inside it that has one, starts with `prefix`.
fn row_key(row: i32, prefix: &str) -> Option<String> {
    let mut nodes = vec![row];
    let mut position = 0;

    while position < nodes.len() {
        let node = nodes[position];
        position += 1;

        if let Some(key) = children::node_record(node)
            .and_then(|record| Some(record.identifier.strip_prefix(prefix)?.to_owned()))
        {
            return Some(key);
        }

        let room = MAX_ROW_NODES - nodes.len();
        nodes.extend(children::discord_children(node).into_iter().take(room));
    }

    None
}

/// Discord tells rows of such a list apart by their place, so they have to stay in it.
fn is_pressed_by_place(record: &NodeRecord) -> bool {
    record
        .events
        .iter()
        .any(|event| event.starts_with(ROW_EVENT))
}

fn ordered(rows: &[i32], keys: &[Option<String>], wanted: &[String]) -> Vec<i32> {
    let first: Vec<usize> = wanted
        .iter()
        .filter_map(|key| keys.iter().position(|found| found.as_ref() == Some(key)))
        .collect();
    let start = keys.iter().position(Option::is_some).unwrap_or(0);
    let others = (start..rows.len()).filter(|position| !first.contains(position));

    (0..start)
        .chain(first.iter().copied())
        .chain(others)
        .map(|position| rows[position])
        .collect()
}

fn keys_of(rows: &[i32], prefix: &str) -> Option<Vec<Option<String>>> {
    let keys: Vec<Option<String>> = rows.iter().map(|row| row_key(*row, prefix)).collect();

    keys.iter().any(Option::is_some).then_some(keys)
}

/// The order `list` should have, or `None` when no addon orders it.
fn wanted_rows(orders: &[RowOrder], list: i32, rows: &[i32]) -> Option<Vec<i32>> {
    let record = children::node_record(list)?;

    if record.kind != LIST || is_pressed_by_place(&record) {
        return None;
    }

    orders.iter().find_map(|order| {
        let keys = keys_of(rows, &order.prefix)?;

        // Until Discord has drawn the rows above, a row can't go in front of them.
        Some(if record.first > 0 {
            rows.to_vec()
        } else {
            ordered(rows, &keys, &order.keys)
        })
    })
}

/// The rows of `list` as an addon orders them, for whoever writes them along with nodes of its own.
pub(super) fn in_order(list: i32, rows: &[i32]) -> Vec<i32> {
    with_state(|state| wanted_rows(&state.orders, list, rows)).unwrap_or_else(|| rows.to_vec())
}

/// The rows along with what addons inserted before and after them.
fn with_added(list: i32, rows: Vec<i32>) -> Vec<i32> {
    super::regions::around(list, super::insert::around(list, rows))
}

/// Writes the order of `list` when what is on screen has another one.
fn put_order(out: &mut Out, state: &mut State, list: i32, rows: &[i32], on_screen: &[i32]) -> bool {
    let wanted = wanted_rows(&state.orders, list, rows).unwrap_or_else(|| rows.to_vec());
    let is_new = wanted != on_screen;

    if is_new {
        out.put_children(list, &with_added(list, wanted.clone()));
    }

    if wanted == rows {
        state.shown.remove(&list);
    } else {
        state.shown.insert(list, wanted);
    }

    is_new
}

fn sets_identifier(data: &[u8], span: &Span) -> bool {
    let wanted = properties::current().accessibility_id;
    let (mut cursor, count) = property_cursor(data, span);

    (0..count).any(|_| {
        let property = cursor.read16();
        let tag = cursor.read8();
        cursor.skip_value(tag, 0);

        !cursor.failed() && property == wanted
    })
}

fn forget_gone_lists(state: &mut State) {
    let is_drawn = |list: &i32| children::node_record(*list).is_some();
    state.shown.retain(|list, _| is_drawn(list));
    state.ranges.retain(|list, _| is_drawn(list));
    state.holding.retain(|list, _| is_drawn(list));
    state.wide.retain(is_drawn);
}

/// Orders the lists again whose rows Discord gave to something else without touching the list.
fn put_reused(out: &mut Out, state: &mut State, reused: &[i32], written: &mut Vec<i32>) -> bool {
    let mut any = false;

    for node in reused {
        let Some(list) = list_above(*node).filter(|list| !written.contains(list)) else {
            continue;
        };

        written.push(list);
        state.holding.remove(&list);
        let rows = children::discord_children(list);
        let on_screen = state.shown.get(&list).cloned();
        any |= put_order(
            out,
            state,
            list,
            &rows,
            on_screen.as_deref().unwrap_or(&rows),
        );
    }

    any
}

pub unsafe fn wire_order_rows(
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

    if bytes.is_null() || pointer.is_null() {
        return;
    }

    let mut update = Out::default();
    let any = with_state(|state| {
        if state.orders.is_empty() && state.shown.is_empty() {
            return false;
        }

        let mut any = false;
        let mut written = Vec::new();
        let mut reused = Vec::new();

        for span in spans_of(pointer, count) {
            let data = batch_of(bytes, span);
            match Op::parse(span.op) {
                Some(Op::SetChildren) => {
                    let rows: Vec<i32> = (0..span.child_count)
                        .map(|position| child(data, span, position))
                        .collect();
                    any |= put_order(&mut update, state, span.id, &rows, &rows);
                    state.holding.remove(&span.id);
                    written.push(span.id);
                    reused.push(span.id);
                }
                Some(Op::Update) if sets_identifier(data, span) => reused.push(span.id),
                Some(Op::Remove) => forget_gone_lists(state),
                _ => {}
            }
        }

        put_reused(&mut update, state, &reused, &mut written) || any
    });

    if any && update.failed == 0 {
        if *changed == 0 {
            out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
        }

        *changed = 1;
        out.put(update.written());
    }

    update.discard();
}

fn list_above(node: i32) -> Option<i32> {
    core::iter::successors(Some(node), |node| children::discord_parent(*node))
        .take(MAX_ROW_NODES)
        .find(|node| children::node_record(*node).is_some_and(|record| record.kind == LIST))
}

/// The keys of the rows Discord has drawn, in its own order, whatever order an addon gave them.
pub fn drawn_keys(prefix: &str) -> Vec<String> {
    let Some(list) = children::identified(prefix, true)
        .iter()
        .rev()
        .find_map(|(node, _)| list_above(*node))
    else {
        return Vec::new();
    };

    children::discord_children(list)
        .into_iter()
        .filter_map(|row| row_key(row, prefix))
        .collect()
}

fn drawn_lists(state: &State) -> Vec<i32> {
    let mut lists: Vec<i32> = state.shown.keys().copied().collect();

    for order in &state.orders {
        lists.extend(
            children::identified(&order.prefix, true)
                .iter()
                .filter_map(|(node, _)| list_above(*node)),
        );
    }

    lists.sort_unstable();
    lists.dedup();

    lists
}

/// Writes the lists on screen whose order an addon changed since.
pub unsafe fn astral_wire_refresh_ordered(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let mut out = Out::batch();
    let mut ranges = Vec::new();
    let mut was_wide = Vec::new();
    let is_sent = with_state(|state| {
        if !core::mem::take(&mut state.dirty) {
            return false;
        }

        let mut any = false;

        for list in drawn_lists(state) {
            let rows = children::discord_children(list);
            let on_screen = state.shown.get(&list).cloned();
            any |= put_order(
                &mut out,
                state,
                list,
                &rows,
                on_screen.as_deref().unwrap_or(&rows),
            );
        }

        ranges.extend(state.ranges.values().cloned());
        was_wide = core::mem::take(&mut state.wide);

        any
    });

    for range in ranges {
        if let Some(wider) = widened(&range) {
            super::send_event::deliver(&wider);
        } else if list_of(&range).is_some_and(|list| was_wide.contains(&list)) {
            super::send_event::deliver(&range);
        }
    }

    if !is_sent {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}

fn holds_ordered_rows(state: &mut State, list: i32, record: &NodeRecord) -> bool {
    if let Some(known) = state.holding.get(&list) {
        return *known;
    }

    let holds = record.kind == LIST
        && !is_pressed_by_place(record)
        && children::discord_children(list).iter().any(|row| {
            state
                .orders
                .iter()
                .any(|order| !order.keys.is_empty() && row_key(*row, &order.prefix).is_some())
        });
    state.holding.insert(list, holds);

    holds
}

fn list_of(event: &[u8]) -> Option<i32> {
    let bytes = event.get(LIST_OFFSET..LIST_OFFSET + 4)?;

    Some(i32::from_le_bytes(bytes.try_into().ok()?))
}

fn note_range(state: &mut State, list: i32, event: &[u8]) {
    if state.ranges.len() >= MAX_LISTS && !state.ranges.contains_key(&list) {
        forget_gone_lists(state);
    }

    if state.ranges.len() < MAX_LISTS || state.ranges.contains_key(&list) {
        state.ranges.insert(list, event.to_vec());
    }
}

/// Makes a range start at the first row and end after `rows`, and says whether that changed it.
fn widen_ends(event: &mut [u8], rows: i32) -> Option<bool> {
    let (start, end) = (property_named(START)?, property_named(END)?);
    let starts = [Some(start), property_named("restStart")];
    let ends = [Some(end), property_named("restEnd")];
    let mut found = Vec::new();
    let mut cursor = Cursor::new(event, PAYLOAD_OFFSET);

    if cursor.read8() != Tag::Map as u8 {
        return None;
    }

    let fields = cursor.read32();

    for _ in 0..fields {
        let property = cursor.read16();
        let tag = cursor.read8();
        let place = cursor.offset();
        cursor.skip_value(tag, 0);

        if cursor.failed() {
            return None;
        }

        let is_start = starts.contains(&Some(property));

        if tag == Tag::Int as u8 && (is_start || ends.contains(&Some(property))) {
            found.push((property, place, is_start));
        }
    }

    if ![start, end]
        .iter()
        .all(|wanted| found.iter().any(|(property, ..)| property == wanted))
    {
        return None;
    }

    let mut is_changed = false;

    for (_, place, is_start) in found {
        let bytes = event.get_mut(place..place + 4)?;
        let asked = i32::from_le_bytes(bytes.try_into().ok()?);
        let wanted = if is_start { 0 } else { asked.max(rows) };
        is_changed |= asked != wanted;
        bytes.copy_from_slice(&wanted.to_le_bytes());
    }

    Some(is_changed)
}

/// The event that asks Discord for every row, when `event` asks for some rows of a list an addon
/// orders. A row can only move up once Discord has drawn it.
pub fn widened(event: &[u8]) -> Option<Vec<u8>> {
    if event.len() < FIELDS_OFFSET {
        return None;
    }

    let kind = u16::from_le_bytes([event[6], event[7]]);

    if Some(kind) != property_named(RANGE) {
        return None;
    }

    let list = list_of(event)?;

    let is_ordering = with_state(|state| {
        note_range(state, list, event);

        !state.orders.is_empty()
    });

    if !is_ordering {
        return None;
    }

    let record = children::node_record(list)?;

    if record.count == 0 || !with_state(|state| holds_ordered_rows(state, list, &record)) {
        return None;
    }

    let mut wider = event.to_vec();

    if !widen_ends(&mut wider, record.count.min(MAX_ROWS))? {
        return None;
    }

    with_state(|state| {
        if !state.wide.contains(&list) {
            state.wide.push(list);
        }
    });

    Some(wider)
}
