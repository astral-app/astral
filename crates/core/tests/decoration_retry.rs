use std::time::Duration;

use astral_core::app::{decoration_retry, pending_updates, refresh_parts};
use astral_core::wire::patch::wire_mark_refresh_busy;

const BATCHES: usize = 1000;

fn planned() -> Vec<Duration> {
    (0..BATCHES)
        .filter_map(|_| decoration_retry::plan())
        .collect()
}

#[test]
fn nothing_wakes_the_phone_until_a_decoration_waits() {
    assert!(planned().is_empty());

    wire_mark_refresh_busy();
    assert_eq!(planned(), [Duration::from_secs(1)]);
    decoration_retry::begin();
    pending_updates();
    assert!(planned().is_empty());

    refresh_parts();
    assert_eq!(planned(), [Duration::from_millis(100)]);
    decoration_retry::begin();
    pending_updates();
    assert!(planned().is_empty());
}
