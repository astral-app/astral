use astral_core::wire::format::{BATCH_VERSION, Span, scan, unknown_op, wire_child_list};
use astral_core::wire::summary::summarise;
use astral_core::wire::tag::Op;
use astral_core::wire::transcode::map_strings;

const LIST: i32 = 58;

fn put_ids(bytes: &mut Vec<u8>, op: u8, parent: i32, ids: &[i32]) {
    bytes.push(op);
    bytes.extend(parent.to_le_bytes());
    bytes.extend((ids.len() as u32).to_le_bytes());

    for id in ids {
        bytes.extend(id.to_le_bytes());
    }
}

fn list_batch(subset_op: u8) -> Vec<u8> {
    let mut bytes = vec![BATCH_VERSION];
    put_ids(&mut bytes, Op::SetChildren as u8, LIST, &[336, 865, 933]);
    put_ids(&mut bytes, subset_op, LIST, &[336, 865]);
    bytes.push(Op::Commit as u8);

    bytes
}

#[test]
fn a_child_subset_keeps_the_batch_readable() {
    let bytes = list_batch(Op::ChildSubset as u8);
    let mut spans = [Span::default(); 4];
    let count = scan(&bytes, &mut spans).expect("scan");
    assert_eq!(count, 3);
    assert_eq!(spans[1].op, Op::ChildSubset as u8);
    assert_eq!((spans[1].id, spans[1].child_count), (LIST, 2));
    assert_eq!(spans[2].op, Op::Commit as u8);
    assert_eq!(unknown_op(&spans[..count]), None);
}

#[test]
fn a_child_subset_does_not_replace_the_child_list() {
    let bytes = list_batch(Op::ChildSubset as u8);
    let mut spans = [Span::default(); 4];
    let count = scan(&bytes, &mut spans).expect("scan");
    let list = unsafe { wire_child_list(bytes.as_ptr(), spans.as_ptr(), count, LIST).as_ref() }
        .expect("list");
    assert_eq!(list.op, Op::SetChildren as u8);
    assert_eq!(list.child_count, 3);
}

#[test]
fn an_unknown_op_keeps_what_came_before_it_readable() {
    let bytes = list_batch(200);
    let mut spans = [Span::default(); 4];
    let count = scan(&bytes, &mut spans).expect("scan");
    assert_eq!(count, 2);
    assert_eq!(unknown_op(&spans[..count]), Some(200));
    assert_eq!(spans[0].op, Op::SetChildren as u8);
    assert_eq!(spans[0].child_count, 3);
    assert_eq!((spans[1].start, spans[1].end), (spans[0].end, bytes.len()));
}

#[test]
fn a_view_signal_and_a_back_plan_leave_the_batch_readable() {
    let mut bytes = list_batch(Op::ChildSubset as u8);
    bytes.push(Op::ViewSignal as u8);
    bytes.extend(LIST.to_le_bytes());
    bytes.push(Op::BackPlan as u8);
    bytes.extend(0_i32.to_le_bytes());
    bytes.extend(2_u32.to_le_bytes());

    for (id, kind, name) in [(2_i32, 6_u8, "home-escape"), (1, 7, "home")] {
        bytes.extend(id.to_le_bytes());
        bytes.extend(0_i32.to_le_bytes());
        bytes.push(kind);
        bytes.extend((name.len() as u16).to_le_bytes());
        bytes.extend(name.as_bytes());
    }

    bytes.push(Op::Commit as u8);

    let mut spans = [Span::default(); 8];
    let count = scan(&bytes, &mut spans).expect("scan");
    assert_eq!(count, 6);
    assert_eq!(unknown_op(&spans[..count]), None);
    assert_eq!((spans[3].op, spans[3].id), (Op::ViewSignal as u8, LIST));
    assert_eq!(spans[4].op, Op::BackPlan as u8);
    assert_eq!(spans[5].op, Op::Commit as u8);

    let (count, line) = summarise(&bytes);
    assert_eq!(count, 6);
    assert!(
        line.contains(r#"[13,0,[[2,0,6,"home-escape"],[1,0,7,"home"]]]"#),
        "{line}"
    );
    assert_eq!(
        map_strings(&bytes, &[], &mut |_, _| None),
        Some(bytes.clone())
    );
}
