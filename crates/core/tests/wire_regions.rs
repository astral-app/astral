use core::ffi::c_int;

use serde_json::json;

use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
use astral_core::wire::out::{AstralWireBuffer, Out};
use astral_core::wire::properties::current;
use astral_core::wire::regions::{
    Registered, astral_wire_refresh_regions, dirty, set_registered, wire_regions,
};

const REGION: i32 = 70;
const FIRST: i32 = 71;
const SECOND: i32 = 72;

fn bytes_of(out: Out) -> Vec<u8> {
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn region_batch() -> Vec<u8> {
    let properties = current();
    let mut out = Out::batch();
    out.create(REGION, b"view", 1);
    out.prop_string(properties.accessibility_id, b"home.region:1");
    out.create(FIRST, b"view", 0);
    out.create(SECOND, b"view", 0);
    out.put_children(REGION, &[FIRST, SECOND]);

    bytes_of(out)
}

fn removal_batch() -> Vec<u8> {
    let mut out = Out::batch();
    out.remove(&[REGION]);

    bytes_of(out)
}

fn rewritten(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut out = Out::default();
    let mut changed: c_int = 0;

    unsafe {
        wire_regions(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };

    let result = (changed != 0)
        .then(|| unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec());
    out.discard();

    result
}

fn refreshed() -> Option<Vec<u8>> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_wire_refresh_regions(&mut buffer) } == 0 {
        return None;
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&mut buffer) };

    Some(bytes)
}

fn children_tail(parent: i32, children: &[i32]) -> Vec<u8> {
    let mut tail = parent.to_le_bytes().to_vec();
    tail.extend((children.len() as u32).to_le_bytes());

    for child in children {
        tail.extend(child.to_le_bytes());
    }

    tail
}

fn region(text: &str, version: u64) -> Registered {
    Registered {
        identifier: 7,
        anchor: "home.region:".into(),
        at_start: false,
        tree: json!({ "type": "view", "children": [{ "type": "text", "text": text }] }),
        version,
    }
}

#[test]
fn a_region_follows_its_anchor_updates_and_leaves() {
    set_registered(vec![region("first draft", 1)]);
    assert!(dirty());
    let _ = refreshed();
    assert!(!dirty());

    let output = rewritten(&region_batch()).expect("the anchor gains the region");
    assert!(contains(&output, b"first draft"));
    let mut spliced = REGION.to_le_bytes().to_vec();
    spliced.extend(3u32.to_le_bytes());
    spliced.extend(FIRST.to_le_bytes());
    spliced.extend(SECOND.to_le_bytes());
    assert!(contains(&output, &spliced));

    set_registered(vec![region("second draft", 2)]);
    let redrawn = refreshed().expect("an update redraws the region");
    assert!(contains(&redrawn, b"second draft"));
    assert!(!contains(&redrawn, b"first draft"));
    assert!(refreshed().is_none());

    set_registered(Vec::new());
    let restored = refreshed().expect("removing the region gives the anchor its own children back");
    assert!(contains(
        &restored,
        &children_tail(REGION, &[FIRST, SECOND])
    ));

    set_registered(vec![region("again", 3)]);
    let _ = refreshed();
    let again = rewritten(&region_batch()).expect("a new anchor gains the region");
    assert!(contains(&again, b"again"));
    let removed = rewritten(&removal_batch()).expect("removing the anchor removes the region");
    assert!(contains(&removed, &REGION.to_le_bytes()));
    assert!(refreshed().is_none());
    set_registered(Vec::new());
    let _ = refreshed();
}
