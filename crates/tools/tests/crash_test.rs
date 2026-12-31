use std::fs;
use std::path::{Path, PathBuf};

use astral_tools::crash_test::{Reported, hunt_for, read_report};

const TRIALS: usize = 400;

const MANIFEST: &str = r#"
schema = 1
id = "example.broken"
name = "Broken"
description = "Fails."
version = "1.0.0"
main = "main.lua"
permissions = ["events.messages", "events.gateway", "discord.messages", "discord.messages.content"]

[[authors]]
name = "astral"
id = "1"
"#;

const REPORT: &str = "A crash.

- Plugin: `example.broken`

```
message: main.lua:3: attempt to index a nil value (field 'member') (started at main.lua:1)
stack
```

| Fact | Value |
| --- | --- |
| locale | de-DE |
| platform | android |
| commit | abc123 |
";

fn addon(name: &str, source: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("crash-{name}"));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("manifest.toml"), MANIFEST).expect("a manifest");
    fs::write(folder.join("main.lua"), source).expect("a source");

    folder
}

fn failing_with(message: &str) -> Reported {
    Reported {
        plugin: "example.broken".into(),
        message: message.into(),
        ..Reported::default()
    }
}

#[test]
fn a_report_says_how_the_addon_failed() {
    let reported = read_report(REPORT).expect("a report");

    assert_eq!(reported.plugin, "example.broken");
    assert_eq!(reported.stage, "message");
    assert_eq!(
        reported.message,
        "main.lua:3: attempt to index a nil value (field 'member')"
    );
    assert_eq!(reported.language, "de-DE");
    assert_eq!(reported.commit, "abc123");
    assert!(reported.android);
}

#[test]
fn an_addon_that_fails_at_its_start_fails_again() {
    let folder = addon("start", "error('no settings yet')\n");
    let found = hunt_for(&folder, &failing_with("no settings yet"), TRIALS).expect("a hunt");

    assert!(found.is_some_and(|found| found.deeds.is_empty()));
}

#[test]
fn an_addon_that_fails_on_a_message_gets_the_steps() {
    let folder = addon(
        "message",
        "astral.events.on(astral.Event.MessageCreate, fn(event)\n\tif event.mentioned then\n\t\terror('mentioned')\n\tend\nend)\n",
    );
    let found = hunt_for(&folder, &failing_with("mentioned"), 60)
        .expect("a hunt")
        .expect("steps");

    assert!(!found.deeds.is_empty());
}

#[test]
fn an_addon_that_works_gets_no_steps() {
    let folder = addon("fine", "astral.log('hello')\n");
    let found = hunt_for(&folder, &failing_with("too long"), 40).expect("a hunt");

    assert_eq!(found, None);
}
