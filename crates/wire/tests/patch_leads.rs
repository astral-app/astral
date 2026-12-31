use core::ffi::{CStr, c_char, c_int};
use std::sync::{Arc, Mutex};

use astral_wire::abi::{AstralNodePatch, AstralPatchTarget, PATCH_PROPS};
use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::out::{AstralWireBuffer, Out};

use astral_wire::patch::{
    astral_wire_refresh_node_patches, astral_wire_request_node_patch_refresh,
    astral_wire_set_node_patcher, astral_wire_set_patch_prefixes, wire_patch_nodes,
};

use astral_wire::properties::{NAMES, current, resolve_names};
use astral_wire::summary::summarise;
use serde_json::{Value, json};

static PATCH: Mutex<Option<Value>> = Mutex::new(None);

fn name_properties() {
    let highest = (0..NAMES.len())
        .filter_map(|index| current().get(index))
        .max();
    let mut names: Vec<Option<String>> = vec![None; usize::from(highest.unwrap()) + 1];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    resolve_names(&names);
}

fn finished(out: Out) -> Vec<u8> {
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn frame(write: impl FnOnce(&mut Out)) -> String {
    let mut batch = Out::batch();
    write(&mut batch);
    let bytes = finished(batch);
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    let scanned = unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) };
    assert_eq!(scanned, 0);

    let mut out = Out::default();
    let mut changed = 0;

    unsafe {
        wire_patch_nodes(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        );
    }

    if changed == 0 {
        return summarise(&bytes).1;
    }

    summarise(&finished(out)).1
}

fn refreshed() -> Option<String> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_wire_refresh_node_patches(&mut buffer) } == 0 {
        return None;
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) };

    Some(summarise(bytes).1)
}

fn with_new_patch(patch: Option<Value>) -> Option<String> {
    *PATCH.lock().unwrap() = patch;
    astral_wire_request_node_patch_refresh();

    refreshed()
}

/// Gives a row a height by the path to its parent, a margin by a path back to itself, and spacing by its id.
unsafe fn row_patcher(target: *const AstralPatchTarget, patch: *mut AstralNodePatch) -> c_int {
    let kind = unsafe { CStr::from_ptr((*target).kind) };
    let wanted = match kind.to_bytes() {
        b"^" => "height",
        b"^>" => "margin",
        _ => "gap",
    };
    let Some(value) = PATCH
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|props| props.get(wanted).cloned())
    else {
        return 0;
    };

    let patch = unsafe { &mut *patch };
    patch.fields |= PATCH_PROPS;
    let props = Arc::make_mut(patch.props.get_or_insert_default());
    props.insert(wanted.to_owned(), value);

    1
}

fn set_prefixes(prefixes: &[&CStr]) {
    let pointers: Vec<*const c_char> = prefixes.iter().map(|prefix| prefix.as_ptr()).collect();
    unsafe { astral_wire_set_patch_prefixes(pointers.as_ptr(), pointers.len()) };
}

#[test]
fn a_row_patched_by_a_path_and_by_its_id_keeps_both() {
    const BY_PATH: [&CStr; 2] = [c"dm.row:\x1e^", c"dm.row:\x1e^>"];
    const BY_BOTH: [&CStr; 3] = [c"dm.row:\x1e^", c"dm.row:\x1e^>", c"dm.row:"];
    let row = |out: &mut Out, stack: i32| {
        out.create(stack, b"stack", 1);
        out.prop_number(current().height, 53.0);
        out.create(stack + 1, b"view", 3);
        out.prop_number(current().gap, 2.0);
        out.prop_string(current().accessibility_id, b"dm.row:100000000000000001");
        out.prop_quad(current().margin, [8.0, 4.0, 8.0, 1.0]);
        out.put_children(stack, &[stack + 1]);
    };
    let height = |height: u32| format!("[[{},5,{height}]]", current().height);
    let margin = |top: u32| format!("[{},9,[8,{top},8,1]]", current().margin);
    let gap = |value: &str| format!("[{},{value}]", current().gap);

    name_properties();
    astral_wire_set_node_patcher(Some(row_patcher));
    let layout = json!({ "height": 93, "margin": [8, 44, 8, 1], "gap": 6 });

    set_prefixes(&BY_PATH);
    *PATCH.lock().unwrap() = Some(layout.clone());
    let drawn = frame(|out| row(out, 1));
    assert!(
        drawn.contains(&height(93)) && drawn.contains(&margin(44)),
        "{drawn}"
    );

    set_prefixes(&BY_BOTH);
    let both = with_new_patch(Some(layout.clone())).expect("the id's patch joins");
    assert!(
        both.contains(&margin(44)) && both.contains(&gap("5,6")),
        "{both}"
    );

    set_prefixes(&[]);
    let restored = with_new_patch(None).expect("puts everything back");
    assert!(
        restored.contains(&height(53)) && restored.contains(&margin(4)),
        "{restored}"
    );

    set_prefixes(&BY_BOTH);
    *PATCH.lock().unwrap() = Some(layout);
    let drawn = frame(|out| row(out, 11));
    assert!(
        drawn.contains(&margin(44)) && drawn.contains(&gap("5,6")),
        "{drawn}"
    );
    let restored = with_new_patch(None).expect("puts a row drawn with both back too");
    assert!(
        restored.contains(&height(53)) && restored.contains(&margin(4)),
        "{restored}"
    );
}
