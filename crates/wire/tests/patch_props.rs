use core::ffi::{CStr, c_char, c_int};
use std::sync::{Arc, Mutex};

use astral_wire::abi::{AstralNodePatch, AstralPatchTarget, PATCH_OPACITY, PATCH_PROPS};
use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::out::{AstralWireBuffer, Out};

use astral_wire::patch::{
    astral_wire_refresh_node_patches, astral_wire_request_node_patch_refresh,
    astral_wire_set_node_patcher, astral_wire_set_patch_prefixes, wire_patch_nodes,
};

use astral_wire::properties::{NAMES, current, property_named, resolve_names};
use astral_wire::summary::summarise;
use serde_json::{Value, json};

const NODE: i32 = 900;
const LINES: usize = 1000;
const SPACING: usize = 1001;
const TITLE: usize = 1002;

static PATCH: Mutex<Option<(u32, Value)>> = Mutex::new(None);

fn name_properties() {
    let mut names: Vec<Option<String>> = vec![None; TITLE + 1];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names[LINES] = Some("numberOfLines".to_owned());
    names[SPACING] = Some("letterSpacing".to_owned());
    names[TITLE] = Some("tooltip".to_owned());
    resolve_names(&names);
}

unsafe fn patcher(_: *const AstralPatchTarget, patch: *mut AstralNodePatch) -> c_int {
    let Some((fields, props)) = PATCH.lock().unwrap().clone() else {
        return 0;
    };

    let patch = unsafe { &mut *patch };
    patch.fields = PATCH_PROPS | fields;
    patch.opacity = 0.25;
    patch.props = props.as_object().cloned().map(Arc::new);

    1
}

fn set_patch(patch: Option<(u32, Value)>) {
    *PATCH.lock().unwrap() = patch;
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

fn with_new_patch(patch: Option<(u32, Value)>) -> Option<String> {
    set_patch(patch);
    astral_wire_request_node_patch_refresh();

    refreshed()
}

fn text(out: &mut Out, id: i32, identifier: &[u8]) {
    out.create(id, b"text", 3);
    out.prop_string(current().accessibility_id, identifier);
    out.prop_int(LINES as u16, 2);
    out.prop_number(SPACING as u16, 1.5);
}

fn set_prefix(prefix: &CStr) {
    let pointers: [*const c_char; 1] = [prefix.as_ptr()];
    unsafe { astral_wire_set_patch_prefixes(pointers.as_ptr(), 1) };
}

#[test]
fn a_patch_sets_properties_by_name_and_puts_them_back() {
    name_properties();
    assert_eq!(property_named("numberOfLines"), Some(LINES as u16));
    set_prefix(c"demo.");
    astral_wire_set_node_patcher(Some(patcher));

    set_patch(Some((
        0,
        json!({
            "numberOfLines": 5, "letterSpacing": 3, "accessibilityId": "mine",
            "opacity": 0.5, "unheardOf": 1, "tooltip": "hello",
        }),
    )));
    let line = frame(|out| text(out, NODE, b"demo.one"));
    assert!(line.contains("[2,900,[[1000,3,5],[1001,5,3]]]"), "{line}");
    assert!(!line.contains("mine") && !line.contains("hello"), "{line}");

    let line = frame(|out| {
        out.create(NODE + 1, b"view", 2);
        out.prop_string(TITLE as u16, b"Discord's own");
        out.prop_number(current().opacity, 0.75);
    });
    assert!(!line.contains("[2,900"), "{line}");
    let line = refreshed().expect("the kinds are known now");
    assert!(
        line.contains("[1000,3,5]") && line.contains("[1001,5,3]") && line.contains("hello"),
        "{line}"
    );

    let line = frame(|out| {
        out.update(NODE, 1);
        out.prop_int(LINES as u16, 1);
    });
    let (own, patched) = (line.find("[1000,3,1]"), line.find("[1000,3,5]"));
    assert!(own.is_some() && own < patched, "{line}");

    let line = with_new_patch(Some((0, json!({ "numberOfLines": "many" })))).expect("a change");
    assert!(
        line.contains("[1000,3,1]") && line.contains("[1001,5,1.5]") && line.contains("[1002,0"),
        "{line}"
    );
    assert!(!line.contains("many"), "{line}");

    let line = with_new_patch(Some((
        PATCH_OPACITY,
        json!({ "opacity": 0.5, "numberOfLines": 9 }),
    )))
    .expect("a change");
    assert!(line.contains("0.25") && !line.contains("0.5]"), "{line}");
    assert!(line.contains("[1000,3,9]"), "{line}");

    let line = with_new_patch(None).expect("a change");
    assert!(line.contains("[1000,3,1]"), "{line}");
    assert!(with_new_patch(None).is_none());

    astral_wire_set_node_patcher(None);
}
