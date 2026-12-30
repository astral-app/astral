use core::ptr::null_mut;

#[allow(dead_code)]
#[path = "support/batch.rs"]
mod batch;

#[path = "support/rewriter_setup.rs"]
mod rewriter_setup;

use astral_wire::decorate::astral_wire_stats;
use astral_wire::out::AstralWireBuffer;
use astral_wire::rewrite::{astral_settings_rewrite, astral_wire_buffer_free};
use batch::Batch;

const ROWS: i32 = 100;
const SCREENS: i32 = 50;
const SCREEN: i32 = 900;
const REMOVE: u8 = 4;
const TAG: &[u8] = b"MOD";

fn rewritten(batch: &Batch) -> Vec<u8> {
    let mut buffer = AstralWireBuffer {
        bytes: null_mut(),
        length: 0,
    };

    if unsafe { astral_settings_rewrite(batch.0.as_ptr(), batch.0.len(), &mut buffer) } == 0 {
        return batch.0.clone();
    }

    let bytes = unsafe { core::slice::from_raw_parts(buffer.bytes, buffer.length) }.to_vec();
    unsafe { astral_wire_buffer_free(&mut buffer) };

    bytes
}

fn tags_in(bytes: &[u8]) -> usize {
    bytes
        .windows(TAG.len())
        .filter(|window| *window == TAG)
        .count()
}

fn row_ids(first: i32, rows: i32) -> Vec<i32> {
    (first..first + rows).map(|row| 2000 + row * 4).collect()
}

fn screen_of(first: i32, rows: i32) -> Batch {
    let mut batch = Batch::chat_from(first, rows);
    batch.create(SCREEN, "view", 0);
    batch.children(SCREEN, &row_ids(first, rows));

    batch
}

fn put_removal(batch: &mut Batch, id: i32) {
    batch.byte(REMOVE);
    batch.int(1);
    batch.int(id);
}

fn removal(id: i32) -> Batch {
    let mut batch = Batch::default();
    batch.byte(1);
    put_removal(&mut batch, id);

    batch
}

fn sizes() -> (usize, usize) {
    let stats = astral_wire_stats();

    (stats.tracked_nodes, stats.decorated_rows)
}

#[test]
fn author_tags_keep_appearing_after_many_screens_left() {
    rewriter_setup::set_up_rewriter();
    let empty = sizes();
    assert_eq!(tags_in(&rewritten(&screen_of(0, ROWS))), ROWS as usize);
    let one_screen = sizes();
    assert!(one_screen > empty);

    for screen in 1..SCREENS {
        rewritten(&removal(SCREEN));
        rewritten(&screen_of(screen * ROWS, ROWS));
        assert_eq!(sizes(), one_screen, "screen {screen}");
    }

    rewritten(&removal(SCREEN));
    assert_eq!(sizes(), empty);

    let single = SCREENS * ROWS;
    assert_eq!(tags_in(&rewritten(&Batch::chat_from(single, 1))), 1);
    let row = 2000 + single * 4;
    rewritten(&removal(row));
    assert_eq!(sizes().1, empty.1);

    let shown = Batch::chat_from(single, 1);
    rewritten(&shown);
    let drawn = sizes();
    let mut again = removal(row);
    again.0.extend_from_slice(&shown.0[1..]);
    rewritten(&again);
    assert_eq!(sizes(), drawn);
}
