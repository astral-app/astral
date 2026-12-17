use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use astral_core::wire::capture::{CapturedScreen, decode};
use astral_guest::{Payload, Tree};
use astral_phone::{Device, Phone, Start, property_names};
use serde_json::{Value, json};

const CHAT: usize = 10;
const WAIT: Duration = Duration::from_secs(5);
const MANIFEST: &str = r#"schema = 1
id = "studio.probe"
name = "Probe"
version = "1.0.0"
description = "Exercises the simulated phone."
main = "main.lua"
permissions = ["ui.toasts", "ui.insert", "ui.dialogs", "ui.clipboard", "storage"]

[[authors]]
name = "adrian"
id = "263689920210534400"
"#;
const PLUGIN: &str = r#"
astral.ui.insert("composer-controls-frame", function()
    return { type = "text", text = "probe button", action = "go" }
end, function(_, action)
    astral.ui.copy("pressed " .. action)
    astral.toasts.show({ title = "Probe toast", content = "from core", duration = 0 })
    astral.ui.confirm({ title = "Really?", message = "From the probe", confirm = "Yes please" }, function(accepted)
        astral.ui.copy("answered " .. tostring(accepted))
    end)
end)
"#;

fn captured(name: &str) -> CapturedScreen {
    let path = format!(
        "{}/../../apps/web/public/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    decode(&std::fs::read(path).expect("a captured screen")).expect("a capture")
}

fn screen(capture: &CapturedScreen, through: usize) -> Tree {
    let mut tree = Tree::default();

    for batch in &capture.batches[..through] {
        assert!(tree.apply(batch));
    }

    tree
}

fn state_directory() -> PathBuf {
    let root = std::env::temp_dir().join(format!("astral-phone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let plugin = root.join("plugins/studio-probe");
    std::fs::create_dir_all(&plugin).expect("a plugin folder");
    std::fs::write(plugin.join("manifest.toml"), MANIFEST).expect("a manifest");
    std::fs::write(plugin.join("main.lua"), PLUGIN).expect("a plugin");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");

    root
}

fn nodes<'a>(tree: &'a Value, found: &mut Vec<&'a Value>) {
    found.push(tree);

    for child in tree["children"].as_array().into_iter().flatten() {
        nodes(child, found);
    }
}

fn parent_of_text(tree: &Value, text: &str) -> Option<i32> {
    let mut found = Vec::new();
    nodes(tree, &mut found);
    let holds = |node: &Value| {
        let mut inside = Vec::new();
        nodes(node, &mut inside);
        inside.iter().any(|node| node["props"]["text"] == text)
    };

    found
        .iter()
        .rev()
        .find(|node| {
            node["props"]["on"]
                .as_array()
                .is_some_and(|events| events.contains(&json!("press")))
                && holds(node)
        })
        .and_then(|node| i32::try_from(node["id"].as_i64()?).ok())
}

struct Run {
    phone: Phone,
    started: Instant,
    effects: Vec<Value>,
}

impl Run {
    fn pump(&mut self) {
        let pumped = self
            .phone
            .pump(self.started.elapsed().as_secs_f64() * 1000.0);
        self.effects.extend(pumped.effects);
    }

    fn wait_for<T>(&mut self, what: &str, found: impl Fn(&Run) -> Option<T>) -> T {
        let deadline = Instant::now() + WAIT;

        loop {
            self.pump();

            if let Some(value) = found(self) {
                return value;
            }

            assert!(
                Instant::now() < deadline,
                "{what} never came; {:?}; {}",
                self.effects,
                astral_core::lua::host::plugins_json()
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|plugin| format!(
                        "{} {} {}",
                        plugin["id"], plugin["running"], plugin["error"]
                    ))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn press(&mut self, text: &str) {
        let node = self.wait_for(text, |run| parent_of_text(&run.phone.tree()?, text));
        let pressed = self
            .phone
            .event(node, "press", &Payload::Empty)
            .expect("a known event");
        assert!(pressed.handled, "{text} is astral's own control");
    }

    fn copied(&mut self, text: &str) {
        self.wait_for(text, |run| {
            run.effects
                .contains(&json!({ "kind": "clipboard", "text": text }))
                .then_some(())
        });
    }
}

fn start(root: &Path) -> Run {
    let start: Start = serde_json::from_value(json!({
        "root": root.to_string_lossy(),
        "version": "9.0.0",
    }))
    .expect("a start");
    assert_eq!(start.device, Device::default());

    Run {
        phone: Phone::start(start, &property_names(), |_| Value::Null),
        started: Instant::now(),
        effects: Vec::new(),
    }
}

#[test]
fn a_plugin_runs_on_the_simulated_phone() {
    let root = state_directory();
    let chat = captured("flow");
    let mut run = start(&root);
    assert!(run.phone.show(&screen(&chat, CHAT), &chat.properties));
    run.press("probe button");
    run.copied("pressed go");
    run.wait_for("the toast", |run| {
        run.phone
            .tree()?
            .to_string()
            .contains("Probe toast")
            .then_some(())
    });
    run.press("Yes please");
    run.copied("answered true");
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn every_capture_uses_the_shared_names() {
    let names = property_names();

    for name in ["flow", "session", "settings", "tour", "voice", "emoji"] {
        let table = captured(name).properties;
        assert_eq!(names[..table.len()], table[..], "{name}");
    }
}

#[test]
fn probe_settings() {
    let root = state_directory();
    let settings = captured("settings");
    let mut run = start(&root);
    run.phone.show(&screen(&settings, 20), &settings.properties);
    run.pump();
    let dump = |run: &Run, label: &str| {
        let tree = run.phone.tree().unwrap_or_default();
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        println!("== {label}: {} nodes", found.len());
        for node in &found {
            if node["kind"] == "navigator" {
                let mut props = node["props"].clone();
                props.as_object_mut().map(|fields| fields.remove("on"));
                println!("navigator {} children {} {}", node["id"], node["children"].as_array().map_or(0, Vec::len), props.to_string().chars().take(400).collect::<String>());
            }
            if node["props"]["accessibilityId"].as_str().is_some_and(|id| id.contains("astral")) {
                println!("  {} {} {}", node["id"], node["props"]["accessibilityId"], node["props"]["accessibilityLabel"]);
            }
        }
    };
    dump(&run, "settings");
    let find = |run: &Run, id: &str| {
        let tree = run.phone.tree().unwrap_or_default();
        let mut found = Vec::new();
        nodes(&tree, &mut found);
        found.iter().find(|node| node["props"]["accessibilityId"] == id).and_then(|node| node["id"].as_i64()).map(|id| id as i32)
    };
    for id in ["settings.row.astral.plugins", "settings.row.astral"] {
        let Some(node) = find(&run, id) else { println!("no {id}"); continue };
        println!("press {id}: {:?}", run.phone.event(node, "press", &Payload::Empty));
        for _ in 0..40 { run.pump(); std::thread::sleep(Duration::from_millis(10)); }
        dump(&run, id);
    }
    println!("{:?}", run.effects);
}
