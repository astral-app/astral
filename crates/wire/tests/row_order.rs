use core::ffi::{CStr, c_int};
use std::sync::{Mutex, PoisonError};

use astral_wire::abi::AstralPatchTarget;
use astral_wire::children::{wire_expand_child_edits, wire_reset_child_lists};
use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::insert::{
    AstralInsertNode, INSERT_VIEW, astral_wire_set_insert_prefixes, astral_wire_set_node_inserter,
};
use astral_wire::out::{AstralWireBuffer, Out};
use astral_wire::properties::{NAMES, current, property_named, resolve_names};
use astral_wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};
use astral_wire::row_order::{
    RowOrder, astral_wire_refresh_ordered, dirty, drawn_keys, set_row_orders, widened,
    wire_order_rows,
};
use astral_wire::send_event::set_sender;
use astral_wire::tag::Op;

const LIST: i32 = 1;
const ROWS: [i32; 3] = [10, 20, 30];
const FIRST_NAMED: u16 = 1000;
const EVENT_NAMES: [&str; 5] = ["range", "start", "end", "restStart", "restEnd"];

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
static SENT: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

fn keep(frame: &[u8]) -> bool {
    SENT.lock().unwrap().push(frame.to_vec());

    true
}

fn name_properties() {
    let mut names: Vec<Option<String>> = vec![None; usize::from(FIRST_NAMED)];

    for (index, name) in NAMES.iter().enumerate() {
        names[usize::from(current().get(index).unwrap())] = Some((*name).to_owned());
    }

    names.extend(EVENT_NAMES.map(|name| Some(name.to_owned())));
    resolve_names(&names);
}

/// Scans a batch as Discord's and returns what ordering its rows adds to it.
fn draw(write: impl FnOnce(&mut Out)) -> Vec<u8> {
    let mut batch = Out::batch();
    write(&mut batch);
    let mut spans = vec![Span::default(); MAX_SPANS];
    let (mut count, mut length, mut changed) = (0, 0, 0);
    let mut ordered = Out::default();

    unsafe {
        assert_eq!(
            wire_scan(batch.bytes, batch.length, spans.as_mut_ptr(), &mut count),
            0
        );
        wire_expand_child_edits(
            batch.bytes,
            batch.length,
            spans.as_mut_ptr(),
            &mut count,
            &mut length,
        );
        wire_order_rows(
            batch.bytes,
            spans.as_ptr(),
            count,
            &mut ordered,
            &mut changed,
            batch.length,
        );
    }

    let added = if changed == 0 {
        Vec::new()
    } else {
        ordered.written()[batch.length..].to_vec()
    };
    batch.discard();
    ordered.discard();

    added
}

fn rename(out: &mut Out, node: i32, identifier: &str) {
    out.update(node, 1);
    out.prop_string(current().accessibility_id, identifier.as_bytes());
}

fn sent() -> Vec<Vec<u8>> {
    core::mem::take(&mut *SENT.lock().unwrap())
}

fn children_of(parent: i32, children: &[i32]) -> Vec<u8> {
    let mut out = Out::default();
    out.put_children(parent, children);
    let written = out.written().to_vec();
    out.discard();

    written
}

fn refreshed() -> Option<Vec<u8>> {
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    if unsafe { astral_wire_refresh_ordered(&mut buffer) } == 0 {
        return None;
    }

    Some(unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec())
}

fn ends_with(update: Option<Vec<u8>>, rows: &[i32]) -> bool {
    update.is_some_and(|update| {
        let wanted = children_of(LIST, rows);

        update.windows(wanted.len()).any(|part| part == wanted)
    })
}

fn draw_list(first: i32, event: &[u8]) -> Vec<u8> {
    draw(|out| {
        out.create(LIST, b"list", 3);
        out.prop_int(current().first, first);
        out.prop_int(current().count, 3);
        out.prop_events(current().on, event);

        for row in ROWS {
            out.create(row, b"stack", 0);
            out.create(row + 1, b"view", 1);
            out.prop_string(
                current().accessibility_id,
                format!("dm.row:{row}").as_bytes(),
            );
            out.put_children(row, &[row + 1]);
        }

        out.create(5, b"view", 0);
        out.put_children(LIST, &[5, 10, 20, 30]);
    })
}

fn order(keys: &[&str]) {
    set_row_orders(vec![RowOrder {
        prefix: "dm.row:".to_owned(),
        keys: keys.iter().map(|key| (*key).to_owned()).collect(),
    }]);
}

fn range_event(start: i32, end: i32) -> Vec<u8> {
    let mut event = vec![1, 1];
    event.extend(LIST.to_le_bytes());
    event.extend(property_named("range").unwrap().to_le_bytes());
    event.push(8);
    event.extend(4_u32.to_le_bytes());

    for (name, value) in [
        ("start", start),
        ("end", end),
        ("restStart", start),
        ("restEnd", end),
    ] {
        event.extend(property_named(name).unwrap().to_le_bytes());
        event.push(3);
        event.extend(value.to_le_bytes());
    }

    event
}

#[test]
fn rows_follow_the_order_an_addon_gives_them() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    name_properties();
    set_sender(Some(keep));

    assert!(draw_list(0, b"range").is_empty());
    assert_eq!(widened(&range_event(1, 2)), None);

    assert!(sent().is_empty());
    order(&["30", "gone"]);
    assert!(dirty());
    assert!(ends_with(refreshed(), &[5, 30, 10, 20]));
    assert_eq!(
        sent(),
        [range_event(0, 3)],
        "asks for the rows below at once"
    );
    assert!(!dirty());
    assert_eq!(drawn_keys("dm.row:"), ["10", "20", "30"]);
    assert_eq!(refreshed(), None);

    assert_eq!(widened(&range_event(1, 2)), Some(range_event(0, 3)));
    assert_eq!(widened(&range_event(0, 3)), None);

    let redrawn = draw(|out| out.put_children(LIST, &[5, 20, 10, 30]));
    assert_eq!(redrawn, children_of(LIST, &[5, 30, 20, 10]));

    let reused = draw(|out| {
        rename(out, 11, "dm.row:30");
        rename(out, 31, "dm.row:10");
    });
    assert_eq!(
        reused,
        children_of(LIST, &[5, 10, 20, 30]),
        "follows the row that now shows the DM"
    );
    draw(|out| {
        rename(out, 11, "dm.row:10");
        rename(out, 31, "dm.row:30");
    });

    assert!(widened(&range_event(1, 2)).is_some());
    order(&[]);
    assert!(ends_with(refreshed(), &[5, 20, 10, 30]));
    assert_eq!(
        sent(),
        [range_event(1, 2)],
        "gives back the rows nobody needs"
    );
    assert_eq!(widened(&range_event(1, 2)), None);

    order(&["30"]);
    assert!(
        draw_list(1, b"range").is_empty(),
        "a row stays put until the rows above it are drawn"
    );
    assert!(
        draw_list(0, b"rowPress").is_empty(),
        "rows found by place keep it"
    );
    assert!(
        widened(&range_event(1, 2)).is_some(),
        "they are all drawn nonetheless"
    );

    set_row_orders(Vec::new());
    set_sender(None);
}

static INSERTED: [&CStr; 1] = [c"dm-list"];

unsafe fn insert_one(
    _: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    _: usize,
    _: *mut c_int,
) -> c_int {
    let mut node = AstralInsertNode::empty();
    node.kind = INSERT_VIEW;
    node.parent = -1;
    unsafe { nodes.write(node) };

    1
}

/// The children a whole rewrite of the batch leaves the list with.
fn rewritten(write: impl FnOnce(&mut Out)) -> Vec<i32> {
    let mut batch = Out::batch();
    write(&mut batch);
    let mut buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };
    unsafe { astral_settings_rewrite(batch.bytes, batch.length, &mut buffer) };
    batch.discard();
    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_wire_buffer_free(&mut buffer) };
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let list = spans[..count]
        .iter()
        .rev()
        .find(|span| span.op == Op::SetChildren && span.id == LIST)
        .expect("the list gets children");

    (0..list.child_count as usize)
        .map(|index| {
            let at = list.children + index * 4;
            i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
        })
        .collect()
}

#[test]
fn nodes_an_addon_inserts_into_the_list_stay() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    name_properties();
    wire_reset_child_lists();
    astral_wire_set_node_inserter(Some(insert_one));
    unsafe { astral_wire_set_insert_prefixes([INSERTED[0].as_ptr()].as_ptr(), 1) };
    order(&["30"]);
    let drawn = rewritten(|out| {
        out.create(LIST, b"list", 1);
        out.prop_string(current().accessibility_id, b"dm-list");

        for row in ROWS {
            out.create(row, b"stack", 1);
            out.prop_string(
                current().accessibility_id,
                format!("dm.row:{row}").as_bytes(),
            );
        }

        out.put_children(LIST, &ROWS);
    });
    assert_eq!(&drawn[..3], [30, 10, 20]);
    assert_eq!(drawn.len(), 4, "the inserted node comes after them");

    let redrawn = rewritten(|out| out.put_children(LIST, &[20, 30, 10]));
    assert_eq!(redrawn, [30, 20, 10, drawn[3]]);
    set_row_orders(Vec::new());
    astral_wire_set_node_inserter(None);
}
