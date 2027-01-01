use super::fast_map::{HashMap, HashSet};
use super::tag::Op;
use core::ffi::c_int;
use std::sync::{Mutex, RwLock};

use super::format::{Span, batch_of, child, find_string, find_tag, spans_of, type_is};
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::properties;
use super::theme::{shown_color, tracked_color};

const CAPACITY: usize = 8192;
const MAX_NAME: usize = 64;
const ICON_PREFIXES: [&[u8]; 2] = [b"res://ic_", b"res://astral_"];
const TINTED_PREFIX: &[u8] = b"res://astral_tinted_";
const SCHEME: usize = b"res://".len();

/// Whether an icon pack can replace the image at `uri`: Discord's `ic_` icons and astral's own untinted assets.
pub fn packable_icon(uri: &[u8]) -> bool {
    ICON_PREFIXES
        .iter()
        .any(|prefix| uri.len() > prefix.len() && uri.starts_with(prefix))
        && !uri.starts_with(TINTED_PREFIX)
}

static IMAGES: Mutex<Option<HashMap<i32, Vec<u8>>>> = Mutex::new(None);

static OWN_COLORS: RwLock<Vec<Vec<u8>>> = RwLock::new(Vec::new());

/// Names the icons that are shown in the colours of their picture instead of the one Discord gives them.
pub fn set_own_colors(names: Vec<String>) {
    let mut names: Vec<Vec<u8>> = names.into_iter().map(String::into_bytes).collect();
    names.sort_unstable();

    if let Ok(mut own) = OWN_COLORS.write() {
        *own = names;
    }
}

fn is_own_colored(name: &[u8]) -> bool {
    OWN_COLORS.read().is_ok_and(|own| {
        own.binary_search_by(|other| other.as_slice().cmp(name))
            .is_ok()
    })
}

/// The nodes that show such an icon now.
pub(super) fn own_colored_nodes() -> HashSet<i32> {
    if OWN_COLORS.read().is_ok_and(|own| own.is_empty()) {
        return HashSet::default();
    }

    IMAGES
        .lock()
        .ok()
        .and_then(|images| {
            let nodes = images.as_ref()?.iter();

            Some(
                nodes
                    .filter(|(_, name)| is_own_colored(name))
                    .map(|(id, _)| *id)
                    .collect(),
            )
        })
        .unwrap_or_default()
}

fn put_tint(out: &mut Out, node: i32, tint: u16, is_own_colored: bool) {
    if is_own_colored {
        out.update(node, 1);
        out.prop_unset(tint);
    } else if let Some(color) = tracked_color(node, tint) {
        out.update(node, 1);
        out.prop_long(tint, i64::from(shown_color(color)));
    }
}

/// Takes Discord's colour off the icons that bring their own, and gives it back when a node changes to another icon.
pub unsafe fn wire_keep_icon_colors(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    if OWN_COLORS.read().map_or(true, |own| own.is_empty()) {
        return;
    }

    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let properties = properties::current();
    let own = own_colored_nodes();

    for span in spans_of(pointer, count) {
        if span.op != Op::Create && span.op != Op::Update {
            continue;
        }

        let data = batch_of(bytes, span);
        let has_tint = find_tag(data, span, properties.tint).is_some();
        let is_own = own.contains(&span.id);

        let changes_icon = span.op == Op::Update
            && find_string(data, span, properties.uri).is_some_and(packable_icon);

        if !(is_own && has_tint || changes_icon) {
            continue;
        }

        if *changed == 0 {
            out.put(unsafe { core::slice::from_raw_parts(bytes, length) });
            *changed = 1;
        }

        put_tint(out, span.id, properties.tint, is_own);
    }
}

fn icon_name(uri: &[u8]) -> Option<&[u8]> {
    if !packable_icon(uri) {
        return None;
    }

    let name = &uri[SCHEME..];
    let name = name.split(|byte| *byte == b'#').next().unwrap_or(name);

    (name.len() < MAX_NAME).then_some(name)
}

fn observe(images: &mut HashMap<i32, Vec<u8>>, bytes: &[u8], span: &Span) {
    let Some(uri) = find_string(bytes, span, properties::current().uri) else {
        return;
    };

    let Some(name) = icon_name(uri) else { return };

    if images.len() >= CAPACITY && !images.contains_key(&span.id) {
        return;
    }

    images.insert(span.id, name.to_vec());
}

pub unsafe fn wire_track_images(bytes: *const u8, pointer: *const Span, count: usize) {
    let Ok(mut images) = IMAGES.lock() else {
        return;
    };

    let images = images.get_or_insert_with(HashMap::default);

    for removed in super::children::removed_descendants().iter() {
        images.remove(removed);
    }

    for span in spans_of(pointer, count) {
        let data = batch_of(bytes, span);

        if span.op == Op::Create && type_is(data, span, b"image") {
            if images.len() < CAPACITY {
                images.entry(span.id).or_default().clear();
            }

            observe(images, data, span);
        } else if span.op == Op::Update && images.contains_key(&span.id) {
            observe(images, data, span);
        }

        if span.op != Op::Remove {
            continue;
        }

        for position in 0..span.child_count {
            images.remove(&child(data, span, position));
        }
    }
}

pub unsafe fn astral_wire_refresh_images(buffer: *mut AstralWireBuffer, generation: u32) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let Ok(images) = IMAGES.lock() else { return 0 };

    let Some(images) = images.as_ref() else {
        return 0;
    };

    let properties = properties::current();
    let mut out = Out::batch();
    let mut updates = 0;

    for (id, name) in images.iter().filter(|(_, name)| !name.is_empty()) {
        let mut uri = b"res://".to_vec();
        uri.extend_from_slice(name);

        if generation != 0 {
            uri.extend_from_slice(format!("#{generation}").as_bytes());
        }

        out.update(*id, 1);
        out.prop_string(properties.uri, &uri);
        put_tint(&mut out, *id, properties.tint, is_own_colored(name));
        updates += 1;
    }

    if updates == 0 {
        out.discard();
        return 0;
    }

    if out.finish(buffer) { updates } else { 0 }
}
