use std::time::{Duration, SystemTime, UNIX_EPOCH};

use astral_phone::Simulator;
use astral_phone::addon_test::{AddonTest, Progress};
use serde_json::{Value, json};

const PROBE: &str = "studio.probe";
const FILE: &str = "probe-test.lua";

const MANIFEST: &str = r#"schema = 1
id = "studio.probe"
name = "Probe"
version = "1.0.0"
description = "Is tested on the simulated phone."
main = "main.lua"
permissions = ["discord.messages.send"]

[[authors]]
name = "adrian"
id = "224617799434108928"
"#;

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn phone(folder: &std::path::Path) -> Simulator {
    let addon = folder.join("plugins/studio-probe");
    std::fs::create_dir_all(&addon).expect("an addon's folder");
    std::fs::write(
        folder.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");
    std::fs::write(addon.join("manifest.toml"), MANIFEST).expect("a manifest");
    std::fs::write(addon.join("main.lua"), "print('running')").expect("an addon");
    let setup = serde_json::from_value(json!({
        "root": folder.to_string_lossy(), "version": "9.0.0", "now_ms": now_ms(), "scene": "usual",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
    simulator.boot();

    simulator
}

fn run(simulator: &mut Simulator, source: &str) -> (Progress, Vec<usize>) {
    let mut test = AddonTest::load(PROBE, FILE, source).expect("a test");
    let mut lines = Vec::new();

    loop {
        let progress = test.advance(simulator);
        lines.extend(test.take_steps().into_iter().map(|step| step.line));

        if !matches!(progress, Progress::Running { .. }) {
            return (progress, lines);
        }

        std::thread::sleep(Duration::from_millis(5));
        simulator.tick(now_ms());
    }
}

#[test]
fn a_test_stops_on_the_line_that_fails_and_leaves_the_phone_usable() {
    let folder = std::env::temp_dir().join(format!("astral-addon-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let mut simulator = phone(&folder);

    let (progress, lines) = run(
        &mut simulator,
        "local sent = phone.send(\"hello\"):wait()\nassert(sent.status == 200)\n\nassert(phone.sent().content == \"goodbye\")\nphone.send(\"never\")\n",
    );

    let Progress::Failed { line, message } = progress else {
        panic!("{progress:?}");
    };

    assert_eq!(line, 4, "{message}");
    assert_eq!(lines, [1]);

    let (progress, _) = run(
        &mut simulator,
        "phone.send(\"still here\"):wait()\nassert(phone.sent().content == \"still here\")\n",
    );
    assert_eq!(progress, Progress::Passed);

    for source in [
        "phone.send(\"one\"):wait()\nlocal a = 1\nassert(a == 2)\n",
        "phone.send(\"two\"):wait()\n\nerror(\"stop here\")\n",
    ] {
        let (progress, _) = run(&mut simulator, source);
        assert!(
            matches!(progress, Progress::Failed { line: 3, .. }),
            "{progress:?}"
        );
    }

    let _ = std::fs::remove_dir_all(&folder);
}
