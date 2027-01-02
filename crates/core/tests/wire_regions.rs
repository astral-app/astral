use core::ffi::c_int;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};
use astral_core::wire::out::{AstralWireBuffer, Out};
use astral_core::wire::properties::current;
use astral_core::wire::regions::{
    Registered, astral_wire_refresh_regions, dirty, draws, keyed, set_registered, wire_regions,
};

const REGION: i32 = 70;
const FIRST: i32 = 71;
const SECOND: i32 = 72;

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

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
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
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

fn list(items: &[(&str, &str)], version: u64) -> Registered {
    let children: Vec<Value> = items
        .iter()
        .map(|(key, text)| json!({ "type": "text", "key": key, "text": text }))
        .collect();

    Registered {
        tree: json!({ "type": "view", "key": "list", "children": children }),
        ..region("", version)
    }
}

#[test]
fn nodes_with_a_key_stay_across_updates() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    set_registered(vec![list(&[("a", "first"), ("b", "second")], 10)]);
    let _ = refreshed();
    rewritten(&region_batch()).expect("the anchor gains the region");
    let (root, first, second) = (
        keyed(7, "list").unwrap(),
        keyed(7, "a").unwrap(),
        keyed(7, "b").unwrap(),
    );
    assert!(draws(first) && !draws(FIRST));
    assert_eq!(keyed(7, "gone"), None);
    assert_eq!(keyed(8, "a"), None, "another region");

    set_registered(vec![list(&[("b", "second"), ("a", "changed")], 11)]);
    let moved = refreshed().expect("the children changed places");
    assert_eq!(keyed(7, "a"), Some(first));
    assert_eq!(keyed(7, "b"), Some(second));
    assert!(contains(&moved, &children_tail(root, &[second, first])));
    assert!(contains(&moved, b"changed"));
    assert!(
        !contains(&moved, b"second"),
        "what stays the same is not sent again"
    );

    set_registered(vec![list(&[("a", "changed")], 12)]);
    refreshed().expect("one is gone");
    assert_eq!(keyed(7, "b"), None);
    assert!(!draws(second));

    rewritten(&removal_batch());
    set_registered(Vec::new());
    let _ = refreshed();
}

#[test]
fn a_region_stays_when_discord_changes_the_children_around_it() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    set_registered(vec![list(&[("a", "Ada")], 20)]);
    let drawn = rewritten(&region_batch()).expect("the anchor gains the region");
    assert!(contains(&drawn, b"Ada"));

    set_registered(vec![list(&[("a", "Ada")], 21)]);
    let mut out = Out::batch();
    out.put_children(REGION, &[FIRST]);
    let output = rewritten(&bytes_of(out)).expect("the region goes back in");
    let mut beside = REGION.to_le_bytes().to_vec();
    beside.extend(2u32.to_le_bytes());
    beside.extend(FIRST.to_le_bytes());
    let last = output
        .windows(beside.len())
        .rposition(|window| window == beside);
    assert!(last.is_some());

    set_registered(Vec::new());
    let _ = refreshed();
    let _ = rewritten(&removal_batch());
}

#[test]
fn a_scrolling_node_asks_for_its_scroll_events() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let listening = Registered {
        tree: json!({ "type": "native", "kind": "scroll", "scrolled": "astral.scroll.7:moved:region" }),
        ..region("", 20)
    };
    set_registered(vec![listening]);
    let _ = refreshed();
    let drawn = rewritten(&region_batch()).expect("the anchor gains the region");

    for wanted in [
        "astral.scroll.7:moved:region",
        "scrollOffset",
        "scrollSettle",
    ] {
        assert!(contains(&drawn, wanted.as_bytes()), "{wanted}");
    }

    rewritten(&removal_batch());
    set_registered(Vec::new());
    let _ = refreshed();
}
