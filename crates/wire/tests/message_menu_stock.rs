use core::ffi::c_int;

use astral_wire::format::{MAX_SPANS, Span, wire_scan};
use astral_wire::message_menu::{
    AstralMenuEntry, astral_wire_set_message_menu_provider, seen_native_rows,
    set_native_arrangement, wire_message_menu,
};
use astral_wire::out::Out;
use astral_wire::properties::current;

const GROUP: i32 = 10;
const COPY: i32 = 11;
const REPLY: i32 = 12;
const SEPARATOR: i32 = 13;
const PIN: i32 = 14;
const DELETE: i32 = 15;
const COPY_LABEL: i32 = 21;
const REPLY_LABEL: i32 = 22;
const PIN_LABEL: i32 = 24;
const DELETE_LABEL: i32 = 25;

unsafe extern "C" fn no_entries(_: *mut AstralMenuEntry, _: usize) -> usize {
    0
}

fn bytes_of(out: Out) -> Vec<u8> {
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();

    bytes
}

fn action(out: &mut Out, id: i32, name: &[u8], radius: [i64; 4]) {
    let properties = current();
    out.create(id, b"view", 5);
    out.prop_string(
        properties.accessibility_id,
        &[b"message.actions.".as_slice(), name].concat(),
    );
    out.prop_long(properties.radius_top_left, radius[0]);
    out.prop_long(properties.radius_top_right, radius[1]);
    out.prop_long(properties.radius_bottom_left, radius[2]);
    out.prop_long(properties.radius_bottom_right, radius[3]);
}

fn label(out: &mut Out, id: i32, text: &[u8]) {
    out.create(id, b"text", 1);
    out.prop_string(current().text, text);
}

fn menu_batch() -> Vec<u8> {
    let mut out = Out::batch();
    out.create(GROUP, b"view", 0);
    action(&mut out, COPY, b"copy_text", [16, 16, 0, 0]);
    label(&mut out, COPY_LABEL, b"Copy Text");
    action(&mut out, REPLY, b"reply", [0, 0, 16, 16]);
    label(&mut out, REPLY_LABEL, b"Reply");
    out.create(SEPARATOR, b"view", 0);
    action(&mut out, PIN, b"pin", [16, 16, 0, 0]);
    label(&mut out, PIN_LABEL, b"Pin Message");
    action(&mut out, DELETE, b"delete", [0, 0, 16, 16]);
    label(&mut out, DELETE_LABEL, b"Delete Message");
    out.put_children(COPY, &[COPY_LABEL]);
    out.put_children(REPLY, &[REPLY_LABEL]);
    out.put_children(PIN, &[PIN_LABEL]);
    out.put_children(DELETE, &[DELETE_LABEL]);
    out.put_children(GROUP, &[COPY, REPLY, SEPARATOR, PIN, DELETE]);

    bytes_of(out)
}

const DIVIDERS: [i32; 2] = [16, 17];

fn divided_batch() -> Vec<u8> {
    let mut out = Out::batch();
    out.create(GROUP, b"view", 0);
    action(&mut out, COPY, b"edit", [12, 12, 0, 0]);
    action(&mut out, REPLY, b"reply", [0; 4]);
    action(&mut out, PIN, b"forward", [0; 4]);
    action(&mut out, DELETE, b"create_thread", [0, 0, 12, 12]);
    out.create(DIVIDERS[0], b"view", 0);
    out.create(SEPARATOR, b"view", 0);
    out.create(DIVIDERS[1], b"view", 0);
    out.put_children(
        GROUP,
        &[
            COPY,
            DIVIDERS[0],
            REPLY,
            SEPARATOR,
            PIN,
            DIVIDERS[1],
            DELETE,
        ],
    );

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
        wire_message_menu(
            bytes.as_ptr(),
            spans.as_ptr(),
            count,
            &mut out,
            &mut changed,
            bytes.len(),
        )
    };

    (changed != 0).then(|| bytes_of(out))
}

fn children_written(bytes: &[u8], parent: i32) -> Option<Vec<i32>> {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );

    spans[..count]
        .iter()
        .rev()
        .find(|span| span.id == parent && span.child_count > 0)
        .map(|span| {
            let start = span.children;
            (0..span.child_count as usize)
                .map(|index| {
                    let at = start + index * 4;
                    i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
                })
                .collect()
        })
}

fn updated(bytes: &[u8], id: i32) -> bool {
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );

    spans[..count]
        .iter()
        .any(|span| span.op == 2 && span.id == id)
}

#[test]
fn arranges_discords_own_menu_rows() {
    astral_wire_set_message_menu_provider(Some(no_entries));
    let batch = menu_batch();

    set_native_arrangement(Vec::new(), Vec::new());
    assert!(
        rewritten(&batch).is_none(),
        "leaves the menu alone without an arrangement"
    );

    let seen: Vec<(String, String)> = seen_native_rows()
        .into_iter()
        .map(|row| (row.action, row.label))
        .collect();
    assert!(seen.contains(&("copy_text".into(), "Copy Text".into())));
    assert!(seen.contains(&("delete".into(), "Delete Message".into())));

    set_native_arrangement(vec![b"reply".to_vec(), b"copy_text".to_vec()], Vec::new());
    let reordered = rewritten(&batch).expect("reorders Discord's rows");
    assert_eq!(
        children_written(&reordered, GROUP),
        Some(vec![REPLY, COPY, SEPARATOR, PIN, DELETE])
    );
    assert!(
        updated(&reordered, REPLY) && updated(&reordered, COPY),
        "swapped rows trade their rounded corners"
    );
    assert!(
        !updated(&reordered, PIN) && !updated(&reordered, DELETE),
        "the untouched section keeps its corners"
    );

    set_native_arrangement(Vec::new(), vec![b"pin".to_vec()]);
    let hidden = rewritten(&batch).expect("hides one of Discord's rows");
    assert_eq!(
        children_written(&hidden, GROUP),
        Some(vec![COPY, REPLY, SEPARATOR, DELETE])
    );
    assert!(
        updated(&hidden, DELETE),
        "a lone row is rounded on every corner"
    );

    set_native_arrangement(Vec::new(), vec![b"pin".to_vec(), b"delete".to_vec()]);
    let emptied = rewritten(&batch).expect("hides a whole section");
    assert_eq!(children_written(&emptied, GROUP), Some(vec![COPY, REPLY]));

    set_native_arrangement(Vec::new(), Vec::new());
    keeps_a_divided_group_square_inside();
}

fn keeps_a_divided_group_square_inside() {
    let batch = divided_batch();
    set_native_arrangement(vec![b"forward".to_vec(), b"reply".to_vec()], Vec::new());
    let reordered = rewritten(&batch).expect("reorders rows with dividers between them");
    assert_eq!(
        children_written(&reordered, GROUP),
        Some(vec![
            COPY,
            DIVIDERS[0],
            PIN,
            SEPARATOR,
            REPLY,
            DIVIDERS[1],
            DELETE
        ])
    );

    for row in [COPY, PIN, REPLY, DELETE] {
        assert!(!updated(&reordered, row), "row {row} keeps its corners");
    }

    set_native_arrangement(vec![b"forward".to_vec(), b"edit".to_vec()], Vec::new());
    let first = rewritten(&batch).expect("moves a row to the top of the group");
    assert!(updated(&first, PIN) && updated(&first, COPY));
    assert!(!updated(&first, REPLY) && !updated(&first, DELETE));
    set_native_arrangement(Vec::new(), Vec::new());
}
