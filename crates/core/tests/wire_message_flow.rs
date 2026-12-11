use std::time::{Duration, Instant};

use astral_core::wire::message_flow::{Ahead, Flow};

const CHANNEL: u64 = 400;

fn shown(flow: &mut Flow, ids: &[u64], at: Instant) -> Option<Ahead> {
    for id in ids {
        flow.note(*id);
    }

    flow.flush(CHANNEL, at)
}

#[test]
fn opening_a_channel_looks_older_first() {
    let mut flow = Flow::new();
    let ahead = shown(&mut flow, &[110, 120, 130], Instant::now());

    assert_eq!(
        ahead,
        Some(Ahead {
            channel: CHANNEL,
            anchor: 110,
            older: true,
            count: 8,
        })
    );
}

#[test]
fn scrolling_newer_moves_the_anchor_and_fast_scrolls_look_further() {
    let start = Instant::now();
    let mut flow = Flow::new();
    shown(&mut flow, &[100, 110], start);
    let slow = shown(&mut flow, &[120], start + Duration::from_secs(1)).unwrap();
    assert_eq!((slow.anchor, slow.older), (120, false));
    let ids: Vec<u64> = (121..161).collect();
    let fast = shown(&mut flow, &ids, start + Duration::from_millis(1200)).unwrap();
    assert_eq!((fast.anchor, fast.older), (160, false));
    assert!(fast.count > slow.count, "{fast:?} {slow:?}");
}

#[test]
fn rows_already_seen_ask_nothing_and_other_channels_reset() {
    let start = Instant::now();
    let mut flow = Flow::new();
    shown(&mut flow, &[100, 110], start);
    assert_eq!(
        shown(&mut flow, &[105], start + Duration::from_secs(1)),
        None
    );
    flow.note(900);
    let other = flow
        .flush(CHANNEL + 1, start + Duration::from_secs(2))
        .unwrap();
    assert_eq!(
        (other.channel, other.anchor, other.older),
        (CHANNEL + 1, 900, true)
    );
    assert_eq!(flow.flush(0, start), None);
}
