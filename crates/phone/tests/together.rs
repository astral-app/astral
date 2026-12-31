use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use astral_core::lua::host as lua_host;
use astral_core::lua::host::activity;
use astral_phone::together::{Added, Step, compare, general};
use astral_phone::{Input, Setup, Simulator};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(10);
const SOL: &str = "1300000000020000103";
const TEXTS: &str = "studio.texts";
const VOICE: &str = "astral.voice-message-tools";
const MIXED_ROUNDS: usize = 10;
const LED: &str = "ASTRAL_TOGETHER_LED";
const FOLLOWED: &str = "ASTRAL_TOGETHER_FOLLOWED";

const MANIFEST: &str = r#"schema = 1
id = "studio.texts"
name = "Texts"
version = "1.0.0"
description = "Adds words."
main = "main.lua"
permissions = ["ui.insert"]

[[authors]]
name = "adrian"
id = "224617799434108928"
"#;

const WORDS: &str = r#"
astral.ui.insert("composer-controls-frame", fn() return { type = "text", text = "words below" } end)
astral.ui.insert("message.content:", fn() return { type = "text", text = "words beside" } end)
"#;

struct Side {
    simulator: Simulator,
    root: PathBuf,
    tree: Value,
    effects: Vec<Value>,
}

impl Drop for Side {
    fn drop(&mut self) {
        lua_host::stop();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
        * 1000.0
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");

    for entry in std::fs::read_dir(from).expect("an addon").flatten() {
        let target = to.join(entry.file_name());

        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("a file");
        }
    }
}

fn find<'a>(node: &'a Value, wanted: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    if wanted(node) {
        return Some(node);
    }

    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|child| find(child, wanted))
}

fn is_running(plugin: &str) -> bool {
    lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .any(|listed| listed["id"] == plugin && listed["running"] == true)
}

impl Side {
    fn start(is_android: bool, plugin: &str) -> Side {
        let platform = if is_android { "android" } else { "ios" };
        let root =
            std::env::temp_dir().join(format!("astral-together-{}-{platform}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plugins = root.join("plugins");
        std::fs::create_dir_all(&plugins).expect("a folder");
        std::fs::write(
            root.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .expect("settings");

        if plugin == VOICE {
            let released = concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../packages/addons/plugins/voice-message-tools"
            );
            copy_folder(Path::new(released), &plugins.join(plugin));
        } else {
            let folder = plugins.join(plugin);
            std::fs::create_dir_all(&folder).expect("a folder");
            std::fs::write(folder.join("manifest.toml"), MANIFEST).expect("a manifest");
            std::fs::write(folder.join("main.lua"), WORDS).expect("an addon");
        }

        let setup: Setup = serde_json::from_value(json!({
            "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": now_ms(),
            "scene": "usual", "device": { "android": is_android },
        }))
        .expect("a setup");
        activity::record(true);

        let mut side = Side {
            simulator: Simulator::start(setup, |_| Value::Null).expect("a phone"),
            root,
            tree: Value::Null,
            effects: Vec::new(),
        };

        side.add_screen("flow");
        side.simulator.boot();
        side.simulator.lift_rate_limits();
        side.wait("the addon", |_| is_running(plugin));
        side.settle();

        side
    }

    fn add_screen(&mut self, name: &str) {
        let path = format!(
            "{}/../../apps/web/public/screens/{name}.bin",
            env!("CARGO_MANIFEST_DIR")
        );

        if let Ok(bytes) = std::fs::read(path) {
            self.simulator.add_screen(name, &bytes).expect("a screen");
        }
    }

    fn tick(&mut self) -> bool {
        let ticked = self.simulator.tick(now_ms());

        for effect in &ticked.effects {
            if effect["kind"] == "load" {
                self.add_screen(effect["name"].as_str().unwrap_or_default());
            }
        }

        self.effects.extend(ticked.effects);
        let is_drawn = !ticked.frames.is_empty();

        if let Some(frame) = ticked.frames.into_iter().last() {
            self.tree = frame.tree;
        }

        is_drawn
    }

    fn settle(&mut self) {
        let mut quiet = 0;

        while quiet < 10 {
            quiet = if self.tick() { 0 } else { quiet + 1 };
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    fn wait(&mut self, what: &str, done: impl Fn(&Side) -> bool) {
        let deadline = Instant::now() + WAIT;

        while !done(self) {
            assert!(Instant::now() < deadline, "{what} never came");
            std::thread::sleep(Duration::from_millis(5));
            self.tick();
        }
    }

    fn shows(&self, text: &str) -> bool {
        self.tree.to_string().contains(text)
    }

    fn node(&self, name: &str) -> i32 {
        let named = |node: &Value| {
            ["accessibilityId", "accessibilityLabel"]
                .iter()
                .any(|property| node["props"][property] == name)
        };

        let node = find(&self.tree, &named).unwrap_or_else(|| panic!("nothing is called {name}"));

        i32::try_from(node["id"].as_i64().unwrap_or_default()).expect("a node")
    }

    fn tap(&mut self, name: &str) {
        let nodes = vec![self.node(name)];
        assert!(self.simulator.happen(Input::Tap { nodes }), "{name}");
        self.settle();
    }

    fn write(&mut self, text: &str) {
        let node = self.node("composer");
        self.simulator.happen(Input::Type {
            node,
            text: text.to_owned(),
        });
        self.settle();
    }

    fn person(&mut self, command: &Value) {
        self.simulator.act_as(command).expect("it was done");
        self.settle();
    }

    fn steps(&mut self) -> Vec<Step> {
        std::mem::take(&mut self.effects)
            .into_iter()
            .filter(|effect| effect["kind"] == "step")
            .map(|effect| serde_json::from_value(effect).expect("a step"))
            .collect()
    }
}

#[derive(Serialize, Deserialize)]
struct Led {
    steps: Vec<Step>,
    added: Added,
}

/// What the other phone made of the steps it was led through.
#[derive(Serialize, Deserialize)]
struct Followed {
    missing: Vec<String>,
    leads: usize,
    added: Added,
}

/// Leads a phone of the other kind through the steps. It has a process of its own, as one process runs only one Discord.
fn followed(led: &[Led], plugin: &str) -> Vec<Followed> {
    let name = format!("astral-together-{}", std::process::id());
    let asked = std::env::temp_dir().join(format!("{name}-led.json"));
    let answered = std::env::temp_dir().join(format!("{name}-followed.json"));
    std::fs::write(&asked, json!([plugin, led]).to_string()).expect("the steps");
    let output = Command::new(std::env::current_exe().expect("this test"))
        .args([
            "together::the_other_phone",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env(LED, &asked)
        .env(FOLLOWED, &answered)
        .output()
        .expect("the other phone");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let answer = std::fs::read(&answered).expect("an answer");
    let _ = std::fs::remove_file(asked);
    let _ = std::fs::remove_file(answered);

    serde_json::from_slice(&answer).expect("what the other phone did")
}

#[test]
#[ignore = "the other tests start it as the second phone"]
fn the_other_phone() {
    let asked = std::fs::read(std::env::var(LED).expect("the steps")).expect("the steps");
    let (plugin, led): (String, Vec<Led>) = serde_json::from_slice(&asked).expect("the steps");
    let mut android = Side::start(true, &plugin);
    let done: Vec<Followed> = led
        .iter()
        .map(|led| {
            let missing = led
                .steps
                .iter()
                .filter_map(|step| android.simulator.repeat(step, true).err())
                .collect();
            android.settle();

            Followed {
                missing,
                leads: android.steps().len(),
                added: android.simulator.added_by(&plugin),
            }
        })
        .collect();

    std::fs::write(
        std::env::var(FOLLOWED).expect("a place for the answer"),
        json!(done).to_string(),
    )
    .expect("the answer");
}

fn led(side: &mut Side, plugin: &str) -> Led {
    Led {
        steps: side.steps(),
        added: side.simulator.added_by(plugin),
    }
}

fn mixed_round(side: &mut Side, round: usize, plugin: &str) -> Vec<Led> {
    let mut done = Vec::new();
    side.write(&format!("hello {round}"));
    done.push(led(side, plugin));
    side.tap("send");
    done.push(led(side, plugin));
    side.person(&json!({ "kind": "message", "user": SOL, "content": format!("answer {round}") }));
    done.push(led(side, plugin));
    side.simulator.gateway(json!({
        "op": 0, "t": "TYPING_START",
        "d": { "channel_id": side.simulator.channel(), "user_id": SOL, "timestamp": 1 },
    }));
    side.settle();
    done.push(led(side, plugin));
    side.simulator.happen(Input::System {
        event: "app.background".to_owned(),
    });
    side.settle();
    done.push(led(side, plugin));

    done
}

#[test]
fn an_addon_that_only_adds_words_stays_in_step_through_fifty_actions() {
    let led: Vec<Led> = {
        let mut iphone = Side::start(false, TEXTS);
        iphone.simulator.lead(true);

        (0..MIXED_ROUNDS)
            .flat_map(|round| mixed_round(&mut iphone, round, TEXTS))
            .collect()
    };

    assert_eq!(led.len(), 50);
    assert!(led.iter().all(|led| !led.steps.is_empty()));
    assert!(led.iter().all(|led| led.added.parts.len() > 1));

    for (number, (led, followed)) in led.iter().zip(followed(&led, TEXTS)).enumerate() {
        assert_eq!(followed.missing, Vec::<String>::new(), "{:?}", led.steps);
        assert_eq!(followed.leads, 0, "a phone that follows leads none");
        assert_eq!(
            compare(&led.added, &followed.added, true),
            None,
            "after step {number}: {:?}",
            led.steps
        );
    }
}

#[test]
fn the_missing_speed_button_is_named_with_the_call_android_refused() {
    let led = {
        let mut iphone = Side::start(false, VOICE);
        iphone.simulator.lead(true);
        iphone.person(&json!({ "kind": "share", "user": SOL, "part": "voice" }));
        iphone.wait("the speed button", |side| side.shows("Playback speed"));
        let shared = led(&mut iphone, VOICE);
        let speed = find(&iphone.tree, &|node| {
            node["props"]["accessibilityLabel"]
                .as_str()
                .is_some_and(|label| label.starts_with("Playback speed"))
        })
        .and_then(|node| node["props"]["accessibilityLabel"].as_str())
        .expect("a label")
        .to_owned();
        iphone.tap(&speed);

        [shared, led(&mut iphone, VOICE)]
    };

    let followed = followed(&led, VOICE);
    assert_eq!(followed[0].missing, Vec::<String>::new());
    let difference =
        compare(&led[0].added, &followed[0].added, true).expect("only the iPhone has the button");
    assert!(
        difference
            .left
            .as_ref()
            .is_some_and(|part| part.label.starts_with("Playback speed")),
        "{difference:?}"
    );
    let call = difference.call.expect("a call");
    assert_eq!(
        (&*call.call, &*call.left, &*call.right),
        ("set_audio_rate", "true", "false")
    );

    let missing = &followed[1].missing;
    assert!(
        missing
            .first()
            .is_some_and(|missing| missing.contains("Playback speed")),
        "{missing:?}"
    );
}

#[test]
fn a_new_message_has_the_same_name_on_every_phone() {
    let first = astral_world::ids::snowflake(1_797_310_000_000, 7);
    let second = astral_world::ids::snowflake(1_797_310_004_321, 7);

    assert_eq!(
        general(&format!("message.content:{first}")),
        general(&format!("message.content:{second}"))
    );
    assert_eq!(
        general("channel:1580000000000001003"),
        "channel:1580000000000001003"
    );
    assert_eq!(
        general("astral.tap.2:speed:"),
        general("astral.tap.7:speed:")
    );
}

fn screen(texts: &[&str], anchors: &[&str]) -> Added {
    serde_json::from_value(json!({
        "anchors": anchors,
        "parts": texts.iter().map(|text| json!({
            "anchor": anchors[0], "kind": "text", "text": text, "label": "", "pressable": false,
        })).collect::<Vec<_>>(),
        "answers": [],
    }))
    .expect("a screen")
}

#[test]
fn only_what_the_addon_added_counts() {
    let both = screen(&["one", "at 12:04", "two"], &["row"]);

    assert_eq!(
        compare(&both, &screen(&["one", "at 9:31", "two"], &["row"]), true),
        None
    );
    assert_eq!(compare(&both, &screen(&[], &["other"]), true), None);

    let swapped = compare(&both, &screen(&["one", "two", "at 12:04"], &["row"]), true)
        .expect("another order");
    assert_eq!(
        swapped.left.map(|part| part.text),
        Some("at 12:04".to_owned())
    );
    assert_eq!(swapped.right.map(|part| part.text), Some("two".to_owned()));
}

#[test]
fn phones_in_other_languages_may_say_it_differently() {
    let english = screen(&["Save"], &["row"]);
    let german = screen(&["Speichern"], &["row"]);

    assert!(compare(&english, &german, true).is_some());
    assert_eq!(compare(&english, &german, false), None);
    assert!(compare(&english, &screen(&[], &["row"]), false).is_some());
}
