use core::ffi::{CStr, c_char, c_int};
use core::ptr::null_mut;
use std::collections::BTreeSet;
use std::ffi::CString;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, Ordering};

use astral_wire::abi::{AstralNodePatch, AstralPatchTarget, PATCH_OPACITY};

use astral_wire::insert::{
    AstralInsertNode, INSERT_TEXT, astral_wire_refresh_node_inserts,
    astral_wire_set_insert_prefixes, astral_wire_set_node_inserter,
};

use astral_wire::out::AstralWireBuffer;
use astral_wire::patch::{astral_wire_set_node_patcher, astral_wire_set_patch_prefixes};
use astral_wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};

#[allow(dead_code)]
#[path = "support/batch.rs"]
mod batch;

use batch::Batch;

const INSERTS: i32 = 40;
const PATCHES: i32 = 200;
const FIRST_NODE: i32 = 70_000;
const IDENTIFIER: u16 = 9;

static PATCHED: Mutex<BTreeSet<(String, usize)>> = Mutex::new(BTreeSet::new());

fn prefix_of(place: i32) -> String {
    format!("place.{place}:")
}

unsafe fn identifier_of(target: *const AstralPatchTarget) -> (String, usize) {
    let target = unsafe { &*target };
    let identifier = unsafe { CStr::from_ptr(target.identifier) };

    (identifier.to_string_lossy().into_owned(), target.key)
}

unsafe fn insert_label(
    target: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    _capacity: usize,
    at_start: *mut c_int,
) -> c_int {
    let (identifier, key) = unsafe { identifier_of(target) };

    unsafe { write_label(&format!("by {}", &identifier[..key]), nodes, at_start) }
}

unsafe fn insert_name(
    target: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    _capacity: usize,
    at_start: *mut c_int,
) -> c_int {
    let (identifier, _) = unsafe { identifier_of(target) };

    unsafe { write_label(&format!("near {identifier}"), nodes, at_start) }
}

unsafe fn write_label(label: &str, nodes: *mut AstralInsertNode, at_start: *mut c_int) -> c_int {
    let node = unsafe { &mut *nodes };
    *node = AstralInsertNode::empty();
    node.kind = INSERT_TEXT;
    node.parent = -1;

    for (slot, byte) in node.text.iter_mut().zip(label.bytes()) {
        *slot = byte as c_char;
    }

    unsafe { *at_start = 0 };

    1
}

unsafe fn note_patched(target: *const AstralPatchTarget, patch: *mut AstralNodePatch) -> c_int {
    let seen = unsafe { identifier_of(target) };
    PATCHED.lock().expect("patched").insert(seen);
    let patch = unsafe { &mut *patch };
    patch.fields = PATCH_OPACITY;
    patch.opacity = 0.5;

    1
}

fn with_prefixes(places: i32, set: unsafe fn(*const *const c_char, usize)) {
    let prefixes: Vec<CString> = (0..places)
        .map(|place| CString::new(prefix_of(place)).expect("prefix"))
        .collect();
    let pointers: Vec<*const c_char> = prefixes.iter().map(|prefix| prefix.as_ptr()).collect();
    unsafe { set(pointers.as_ptr(), pointers.len()) };
}

fn screen_with(places: i32) -> Batch {
    let mut batch = Batch::default();
    batch.byte(1);

    for place in 0..places {
        batch.create(FIRST_NODE + place, "view", 1);
        batch.string(IDENTIFIER, &format!("{}row", prefix_of(place)));
    }

    batch
}

fn rewritten(batch: &Batch) -> String {
    let mut buffer = AstralWireBuffer {
        bytes: null_mut(),
        length: 0,
    };

    if unsafe { astral_settings_rewrite(batch.0.as_ptr(), batch.0.len(), &mut buffer) } == 0 {
        return String::new();
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) };
    let text = String::from_utf8_lossy(bytes).into_owned();
    unsafe { astral_wire_buffer_free(&mut buffer) };

    text
}

#[test]
fn forty_addons_that_insert_in_different_places_all_show() {
    astral_wire_set_node_inserter(Some(insert_label));
    with_prefixes(INSERTS, astral_wire_set_insert_prefixes);
    let screen = rewritten(&screen_with(INSERTS));

    let missing: Vec<i32> = (0..INSERTS)
        .filter(|place| !screen.contains(&format!("by {}", prefix_of(*place))))
        .collect();

    assert_eq!(missing, Vec::<i32>::new());
}

#[test]
fn two_hundred_patches_all_reach_their_element() {
    astral_wire_set_node_patcher(Some(note_patched));
    with_prefixes(PATCHES, astral_wire_set_patch_prefixes);
    rewritten(&screen_with(PATCHES));

    let expected: BTreeSet<(String, usize)> = (0..PATCHES)
        .map(prefix_of)
        .map(|prefix| (format!("{prefix}row"), prefix.len()))
        .collect();

    assert_eq!(*PATCHED.lock().expect("patched"), expected);
}

#[test]
fn an_addon_inserts_near_a_row_that_another_already_uses() {
    let insert_by = |paths: &[&CStr]| {
        let pointers: Vec<*const c_char> = paths.iter().map(|path| path.as_ptr()).collect();
        unsafe { astral_wire_set_insert_prefixes(pointers.as_ptr(), pointers.len()) };
    };
    const BESIDE: &CStr = c"place.0:\x1f+";
    const AROUND: &CStr = c"place.0:\x1f^";

    astral_wire_set_node_inserter(Some(insert_label));
    insert_by(&[BESIDE]);
    let mut batch = screen_with(1);
    batch.create(FIRST_NODE + 1, "view", 0);
    batch.create(FIRST_NODE + 2, "view", 0);
    batch.children(FIRST_NODE + 2, &[FIRST_NODE, FIRST_NODE + 1]);
    assert!(rewritten(&batch).contains("by "));

    insert_by(&[BESIDE, AROUND]);
    let mut buffer = AstralWireBuffer {
        bytes: null_mut(),
        length: 0,
    };
    assert_ne!(
        unsafe { astral_wire_refresh_node_inserts(&mut buffer) },
        0,
        "the second addon draws without Discord drawing the row again"
    );
    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) };
    assert!(String::from_utf8_lossy(bytes).contains("by "));
    unsafe { astral_wire_buffer_free(&mut buffer) };

    assert_eq!(
        unsafe { astral_wire_refresh_node_inserts(&mut buffer) },
        0,
        "and only once"
    );
}

#[test]
fn addons_that_reach_one_element_from_different_rows_all_show() {
    astral_wire_set_node_inserter(Some(insert_name));
    let paths = [c"place.0:\x1f^", c"place.1:\x1f^"].map(CStr::as_ptr);
    unsafe { astral_wire_set_insert_prefixes(paths.as_ptr(), paths.len()) };
    let mut batch = screen_with(2);
    batch.create(FIRST_NODE + 2, "view", 0);
    batch.children(FIRST_NODE + 2, &[FIRST_NODE, FIRST_NODE + 1]);
    let screen = rewritten(&batch);

    assert!(screen.contains("near place.0:"), "{screen}");
    assert!(screen.contains("near place.1:"), "{screen}");
}

const DMS: i32 = 600;
static TITLED: AtomicI32 = AtomicI32::new(0);

/// Writes a title over one DM, and nothing at the others.
unsafe fn insert_title(
    target: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    _capacity: usize,
    at_start: *mut c_int,
) -> c_int {
    let (identifier, _) = unsafe { identifier_of(target) };

    if identifier != format!("dm.row:{}", TITLED.load(Ordering::Relaxed)) {
        return 0;
    }

    unsafe { write_label(&format!("over {identifier}!"), nodes, at_start) }
}

#[test]
fn a_title_reaches_every_row_of_a_long_list_it_moves_to() {
    astral_wire_set_node_inserter(Some(insert_title));
    let paths = [c"dm.row:\x1f^"].map(CStr::as_ptr);
    unsafe { astral_wire_set_insert_prefixes(paths.as_ptr(), paths.len()) };
    TITLED.store(0, Ordering::Relaxed);
    let mut shown = String::new();

    for dm in 0..DMS {
        let row = FIRST_NODE + dm * 2;
        let mut batch = Batch::default();
        batch.byte(1);
        batch.create(row, "view", 1);
        batch.string(IDENTIFIER, &format!("dm.row:{dm}"));
        batch.create(row + 1, "stack", 0);
        batch.children(row + 1, &[row]);
        shown += &rewritten(&batch);
    }

    assert!(shown.contains("over dm.row:0!"));

    let missing: Vec<i32> = (1..DMS)
        .filter(|dm| {
            TITLED.store(*dm, Ordering::Relaxed);
            let mut buffer = AstralWireBuffer {
                bytes: null_mut(),
                length: 0,
            };

            if unsafe { astral_wire_refresh_node_inserts(&mut buffer) } == 0 {
                return true;
            }

            let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) };
            let is_drawn = String::from_utf8_lossy(bytes).contains(&format!("over dm.row:{dm}!"));
            unsafe { astral_wire_buffer_free(&mut buffer) };

            !is_drawn
        })
        .collect();

    assert_eq!(missing, Vec::<i32>::new());
}
