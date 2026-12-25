use astral_core::app::session_environment::at;
use astral_core::plugins::trace::SessionVersions;
use serde_json::{Value, json};

const STARTED: i64 = 200;

fn now_running() -> Value {
    json!({
        "platform": "ios",
        "astral": "0.59.0",
        "discord": "361",
        "commit": "new",
        "plugins": ["astral.a"],
        "plugin_versions": ["astral.a@2.0.0"],
    })
}

fn crashed() -> SessionVersions {
    SessionVersions {
        started: 100,
        environment: json!({ "platform": "ios", "astral": "0.58.0", "commit": "old" }).to_string(),
        plugins: vec!["astral.a@1.0.0".to_owned()],
    }
}

#[test]
fn a_crash_before_an_update_names_the_versions_that_crashed() {
    let expected = json!({
        "platform": "ios",
        "astral": "0.58.0",
        "commit": "old",
        "plugin_versions": ["astral.a@1.0.0"],
    });

    for time in [None, Some(100), Some(STARTED)] {
        assert_eq!(at(time, now_running(), STARTED, Some(&crashed())), expected);
    }
}

#[test]
fn what_happens_now_names_the_versions_running_now() {
    assert_eq!(
        at(Some(STARTED + 1), now_running(), STARTED, Some(&crashed())),
        now_running()
    );
}

#[test]
fn versions_nobody_saved_are_unknown() {
    let unsaved = SessionVersions {
        environment: String::new(),
        ..crashed()
    };

    for (time, previous) in [
        (None, None),
        (Some(99), Some(&crashed())),
        (None, Some(&unsaved)),
    ] {
        let environment = at(time, now_running(), STARTED, previous);
        assert_eq!(environment["platform"], "ios");
        assert_eq!(environment["astral"], "unknown");
        assert_eq!(environment["discord"], "unknown");
        assert!(environment.get("commit").is_none());
        assert!(environment.get("plugin_versions").is_none());
    }
}
