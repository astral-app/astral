use super::fast_map::HashMap;
use super::tag::Op;
use core::ffi::c_int;
use std::sync::Mutex;

use serde_json::Value;

use super::format::{Span, batch_of, child, spans_of};
use super::identifiers::accessibility_id;
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::rich::Drawn;

const MAX_ANCHORS: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Registered {
    pub identifier: u64,
    pub anchor: String,
    pub at_start: bool,
    pub tree: Value,
    pub version: u64,
}

#[derive(Default)]
struct Anchor {
    region: u64,
    children: Vec<i32>,
    drawn: Option<Drawn>,
    shown: Option<u64>,
}

#[derive(Default)]
struct State {
    registered: Vec<Registered>,
    anchors: HashMap<i32, Anchor>,
    dirty: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> T {
    let mut state = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    work(state.get_or_insert_with(State::default))
}

pub fn set_registered(registered: Vec<Registered>) {
    with_state(|state| {
        if state.registered != registered {
            state.registered = registered;
            state.dirty = true;
        }
    });
}

pub fn registered() -> Vec<Registered> {
    with_state(|state| state.registered.clone())
}

/// The node with this key in the newest copy of a region on screen.
pub fn keyed(region: u64, key: &str) -> Option<i32> {
    with_state(|state| {
        state
            .anchors
            .iter()
            .filter(|(_, anchor)| anchor.region == region)
            .filter_map(|(node, anchor)| Some((*node, anchor.drawn.as_ref()?)))
            .max_by_key(|(node, _)| *node)
            .and_then(|(_, drawn)| drawn.keyed(key))
    })
}

/// Whether a node on screen belongs to a region.
pub fn draws(node: i32) -> bool {
    with_state(|state| {
        state
            .anchors
            .values()
            .filter_map(|anchor| anchor.drawn.as_ref())
            .any(|drawn| drawn.holds(node))
    })
}

pub fn dirty() -> bool {
    with_state(|state| state.dirty)
}

/// Puts the region drawn in `node`, if any, beside its other children.
pub(super) fn around(node: i32, mut children: Vec<i32>) -> Vec<i32> {
    let drawn = with_state(|state| {
        let anchor = state.anchors.get(&node)?;
        let root = anchor.drawn.as_ref()?.id();
        let at_start = state
            .registered
            .iter()
            .any(|region| region.identifier == anchor.region && region.at_start);

        Some((root, at_start))
    });

    match drawn {
        Some((root, true)) => children.insert(0, root),
        Some((root, false)) => children.push(root),
        None => {}
    }

    children
}

fn region_for(registered: &[Registered], identifier: &[u8]) -> Option<u64> {
    registered
        .iter()
        .find(|region| identifier.starts_with(region.anchor.as_bytes()))
        .map(|region| region.identifier)
}

fn merged(node: i32, anchor: &Anchor, at_start: bool) -> Vec<i32> {
    let rows = super::row_order::in_order(node, &anchor.children);

    let Some(root) = anchor.drawn.as_ref().map(Drawn::id) else {
        return rows;
    };

    if at_start {
        std::iter::once(root).chain(rows).collect()
    } else {
        rows.into_iter().chain(std::iter::once(root)).collect()
    }
}

fn forget(out: &mut Out, removed: &[i32]) {
    if removed.is_empty() {
        return;
    }

    out.remove(removed);

    for node in removed {
        super::springs::forget(*node);
    }
}

fn render(
    out: &mut Out,
    registered: &[Registered],
    node: i32,
    anchor: &mut Anchor,
    children_changed: bool,
) -> bool {
    let region = registered
        .iter()
        .find(|region| region.identifier == anchor.region);

    if region.map(|region| region.version) == anchor.shown {
        return false;
    }

    anchor.shown = region.map(|region| region.version);
    let root = anchor.drawn.as_ref().map(Drawn::id);
    let mut removed = Vec::new();

    anchor.drawn = match region {
        Some(region) => super::rich::draw(out, anchor.drawn.take(), &region.tree, &mut removed),
        None => {
            removed.extend(anchor.drawn.take().iter().flat_map(Drawn::nodes));
            None
        }
    };

    if children_changed || anchor.shown.is_none() || anchor.drawn.as_ref().map(Drawn::id) != root {
        out.put_children(
            node,
            &merged(node, anchor, region.is_some_and(|region| region.at_start)),
        );
    }

    forget(out, &removed);

    true
}

fn note_created(state: &mut State, data: &[u8], span: &Span) {
    state.anchors.remove(&span.id);

    if state.anchors.len() >= MAX_ANCHORS {
        return;
    }

    let Some(region) = accessibility_id(data, span)
        .and_then(|identifier| region_for(&state.registered, identifier))
    else {
        return;
    };

    state.anchors.insert(
        span.id,
        Anchor {
            region,
            ..Anchor::default()
        },
    );
}

fn note_removed(out: &mut Out, state: &mut State, data: &[u8], span: &Span) -> bool {
    let mut any = false;

    for position in 0..span.child_count {
        let removed = child(data, span, position);

        if let Some(anchor) = state.anchors.remove(&removed)
            && let Some(drawn) = anchor.drawn
        {
            forget(out, &drawn.nodes());
            any = true;
        }
    }

    any
}

pub unsafe fn wire_regions(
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

    let spans = spans_of(pointer, count);
    let mut update = Out::default();
    let mut any = false;

    with_state(|state| {
        if state.registered.is_empty() && state.anchors.is_empty() {
            return;
        }

        let mut touched = Vec::new();

        for span in spans {
            let data = batch_of(bytes, span);

            match Op::parse(span.op) {
                Some(Op::Create) => {
                    note_created(state, data, span);

                    if state.anchors.contains_key(&span.id) {
                        touched.push(span.id);
                    }
                }
                Some(Op::Remove) => any |= note_removed(&mut update, state, data, span),
                Some(Op::SetChildren) => {
                    if let Some(anchor) = state.anchors.get_mut(&span.id) {
                        anchor.children = (0..span.child_count)
                            .map(|position| child(data, span, position))
                            .collect();
                        touched.push(span.id);
                    }
                }
                _ => {}
            }
        }

        let registered = state.registered.clone();

        for node in touched {
            if let Some(anchor) = state.anchors.get_mut(&node)
                && !render(&mut update, &registered, node, anchor, true)
            {
                let at_start = registered
                    .iter()
                    .find(|region| region.identifier == anchor.region)
                    .is_some_and(|region| region.at_start);
                update.put_children(node, &merged(node, anchor, at_start));
            }

            any = true;
        }
    });

    if any && update.failed == 0 && !update.bytes.is_null() {
        if *changed == 0 {
            out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
        }

        *changed = 1;
        out.put(unsafe { core::slice::from_raw_parts(update.bytes, update.length) });
    }

    update.discard();
}

/// Finds the anchors that were on screen before their region was added, which no create tells about.
fn adopt() {
    let missing = with_state(|state| {
        if !state.dirty {
            return Vec::new();
        }

        state
            .registered
            .iter()
            .filter(|region| {
                !state
                    .anchors
                    .values()
                    .any(|anchor| anchor.region == region.identifier)
            })
            .map(|region| (region.identifier, region.anchor.clone()))
            .collect()
    });

    for (region, anchor) in missing {
        let found: Vec<_> = super::children::identified(&anchor, true)
            .into_iter()
            .map(|(node, _)| (node, super::children::discord_children(node)))
            .collect();

        with_state(|state| {
            for (node, children) in found {
                if state.anchors.len() < MAX_ANCHORS {
                    state.anchors.entry(node).or_insert_with(|| Anchor {
                        region,
                        children,
                        ..Anchor::default()
                    });
                }
            }
        });
    }
}

pub unsafe fn astral_wire_refresh_regions(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    adopt();

    let mut out = Out::batch();
    let sent = with_state(|state| {
        if !state.dirty {
            return false;
        }

        state.dirty = false;
        let registered = state.registered.clone();

        state.anchors.retain(|_, anchor| {
            registered
                .iter()
                .any(|region| region.identifier == anchor.region)
                || anchor.drawn.is_some()
        });

        let mut sent = false;

        for (node, anchor) in &mut state.anchors {
            sent |= render(&mut out, &registered, *node, anchor, false);
        }

        state.anchors.retain(|_, anchor| {
            registered
                .iter()
                .any(|region| region.identifier == anchor.region)
        });

        sent
    });

    if !sent {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}
