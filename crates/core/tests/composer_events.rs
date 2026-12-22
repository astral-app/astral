use std::sync::mpsc;
use std::time::Duration;

use astral_core::app::{self, state};

const CALLBACK_WAIT: Duration = Duration::from_millis(100);

#[test]
fn guest_events_do_not_wait_for_wire_updates() {
    let held = state::wire();
    let (sent, received) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let properties = astral_core::wire::properties::FALLBACK;
        let results = [0, properties.press, properties.change_text].map(|kind| {
            let mut event = [1, 1, 1, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0];
            event[6..8].copy_from_slice(&kind.to_le_bytes());
            app::composer_event(&event)
        });
        sent.send(results).expect("event results");
    });
    let result = received.recv_timeout(CALLBACK_WAIT);
    drop(held);
    worker.join().expect("guest event callback");
    assert!(result.is_ok(), "guest event blocked on a wire update");
}
