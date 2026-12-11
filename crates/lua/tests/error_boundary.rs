use astral_lua::host::boundary::{Boundary, CONSECUTIVE_FAILURES};

#[test]
fn trips_after_consecutive_failures_only() {
    let mut boundary = Boundary::new();

    assert!(!boundary.record("a", 7, false));
    assert!(!boundary.record("a", 7, true));

    for _ in 1..CONSECUTIVE_FAILURES {
        assert!(!boundary.record("a", 7, false));
    }

    assert!(!boundary.tripped("a", 7));
    assert!(boundary.record("a", 7, false));
    assert!(boundary.tripped("a", 7));
    assert!(!boundary.record("a", 7, false));
}

#[test]
fn keeps_each_callback_and_plugin_apart() {
    let mut boundary = Boundary::new();

    for _ in 0..CONSECUTIVE_FAILURES {
        boundary.record("a", 7, false);
    }

    assert!(!boundary.tripped("a", 8));
    assert!(!boundary.tripped("b", 7));

    boundary.forget("a");
    assert!(!boundary.tripped("a", 7));
}
