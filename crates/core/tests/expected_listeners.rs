use std::path::PathBuf;
use std::time::{Duration, Instant};

use astral_core::app::expected_listeners::ExpectedListeners;
use astral_core::lua::enums::Event;

const LONG: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(50);

fn state(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("astral-expected-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn relaunched_after(name: &str, event: Event, longest_wait: Duration) -> ExpectedListeners {
    let state = state(name);
    let previous = ExpectedListeners::new();
    previous.launching(&state, LONG);
    previous.addons_started();
    previous.remember(|listened| listened == event);

    let listeners = ExpectedListeners::new();
    listeners.launching(&state, longest_wait);
    let _ = std::fs::remove_dir_all(&state);
    listeners
}

fn waited(listeners: &ExpectedListeners, event: Event) -> Duration {
    let began = Instant::now();
    listeners.wait_for(event);
    began.elapsed()
}

#[test]
fn a_launch_waits_only_for_what_an_addon_listened_to_last_time() {
    let listeners = relaunched_after("last-time", Event::NotificationPush, LONG);

    assert!(waited(&listeners, Event::ShareReceive) < LONG / 2);

    let began = Instant::now();

    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(SHORT);
            listeners.addons_started();
        });
        listeners.wait_for(Event::NotificationPush);
        let waited = began.elapsed();
        assert!(waited >= SHORT && waited < LONG, "{waited:?}");
    });
}

#[test]
fn a_launch_expects_what_an_addon_listened_to_last_time_until_addons_start() {
    let listeners = relaunched_after("expects", Event::Gateway, LONG);

    assert!(listeners.expects(Event::Gateway));
    assert!(!listeners.expects(Event::ShareReceive));

    listeners.addons_started();
    assert!(!listeners.expects(Event::Gateway));
}

#[test]
fn a_launch_gives_up_on_addons_that_never_start() {
    let listeners = relaunched_after("never-start", Event::NotificationPush, SHORT);

    assert!(waited(&listeners, Event::NotificationPush) < LONG);
    assert!(waited(&listeners, Event::NotificationPush) < SHORT);
}

#[test]
fn nothing_is_forgotten_while_addons_still_start() {
    let state = state("still-starting");
    let first = ExpectedListeners::new();
    first.launching(&state, LONG);
    first.addons_started();
    first.remember(|_| true);

    let killed = ExpectedListeners::new();
    killed.launching(&state, SHORT);
    killed.remember(|_| false);

    let next = ExpectedListeners::new();
    next.launching(&state, SHORT);
    assert!(waited(&next, Event::ShareReceive) >= SHORT / 2);
    let _ = std::fs::remove_dir_all(&state);
}
