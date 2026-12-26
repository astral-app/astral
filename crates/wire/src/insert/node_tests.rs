use super::writing::put_node;
use super::*;
use crate::format::scan;

#[test]
fn a_moving_node_writes_as_many_properties_as_it_counts() {
    let mut node = AstralInsertNode::empty();
    node.kind = INSERT_VIEW;
    node.fields = BACKGROUND | INSERT_MOTION;
    node.background = 0xFF23_A55A;
    node.motion.opacity = 0.2;

    let mut batch = Out::batch();
    put_node(&mut batch, 7, &node);
    batch.create(8, b"stack", 0);

    let written = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
    let mut spans = [Span::default(); 4];

    assert_eq!(scan(written, &mut spans), Some(2));
}

#[test]
fn a_held_action_listens_for_long_presses_too() {
    let held = |tap: &str| {
        let mut node = AstralInsertNode::empty();
        node.kind = INSERT_VIEW;
        write_tap(&mut node, tap);
        let mut batch = Out::batch();
        put_node(&mut batch, 7, &node);
        let written = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) };
        let mut spans = [Span::default(); 2];
        assert_eq!(scan(written, &mut spans), Some(1));
        written.windows(9).any(|window| window == b"longPress")
    };

    assert!(held("astral.tap.1:open|menu:5"));
    assert!(held("astral.tap.1:|menu:5"));
    assert!(!held("astral.tap.1:open:5"));
    assert!(!held("astral.tap.1:open|:5"));
}

fn write_tap(node: &mut AstralInsertNode, tap: &str) {
    for (slot, byte) in node.tap.iter_mut().zip(tap.bytes()) {
        *slot = byte as c_char;
    }
}
