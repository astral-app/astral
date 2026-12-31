use std::path::PathBuf;
use std::time::Duration;

use astral_core::app;
use astral_phone::judge::catch_up::{CatchUp, MESSAGES};
use astral_phone::judge::guard::resting_timers;
use astral_phone::judge::movement::{Movements, Way};
use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

pub const PLUGIN: &str = "studio.judged";
const NOW_MS: f64 = 1_790_000_000_000.0;
const STEP_MS: u64 = 50;

const PERMISSIONS: &str = r#"["discord.api", "events.gateway", "events.messages", "net.discord", "network", "storage", "ui.dialogs", "ui.haptics", "ui.insert", "ui.message_actions", "ui.patch", "ui.toasts", "events.lifecycle"]
network_hosts = ["example.com"]"#;

const CHAT: &[u8] = include_bytes!("../../../apps/web/public/screens/flow.bin");

pub fn phone_with(
    name: &str,
    source: &str,
    device: &Value,
    answer: fn(&Value) -> Value,
) -> (Simulator, PathBuf) {
    let root = std::env::temp_dir().join(format!("astral-judge-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("plugins").join(PLUGIN);
    std::fs::create_dir_all(&folder).expect("a folder");
    std::fs::write(
        root.join("settings.toml"),
        "[astral]\ndeveloper-mode = true\n",
    )
    .expect("settings");
    std::fs::write(
        folder.join("manifest.toml"),
        format!(
            "schema = 1\nid = \"{PLUGIN}\"\nname = \"Judged\"\nversion = \"1.0.0\"\ndescription = \"Is judged.\"\nmain = \"main.lua\"\npermissions = {PERMISSIONS}\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"
        ),
    )
    .expect("a manifest");
    std::fs::write(folder.join("main.lua"), source).expect("a plugin");
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
        "device": device,
    }))
    .expect("a setup");
    astral_core::lua::host::activity::record(true);
    let mut simulator = Simulator::start(setup, answer).expect("a phone");
    simulator.add_screen("flow", CHAT).expect("a chat");
    simulator.boot();
    simulator.tick(NOW_MS);

    (simulator, root)
}

fn rests_for(simulator: &mut Simulator, length_ms: u64) -> Movements {
    simulator.expect_rest();

    for step in 1..=length_ms / STEP_MS {
        std::thread::sleep(Duration::from_millis(STEP_MS));
        simulator.tick(NOW_MS + (step * STEP_MS) as f64);
    }

    simulator.end_rest().expect("a watch")
}

fn moved_by(name: &str, source: &str, still: bool, length_ms: u64) -> Movements {
    let (mut simulator, root) =
        phone_with(name, source, &json!({ "reduced_motion": still }), |_| {
            Value::Null
        });
    let movements = rests_for(&mut simulator, length_ms);
    app::set_reduced_motion(false);
    let _ = std::fs::remove_dir_all(root);

    movements
}

const LOOP: &str = r#"
astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "view", width = 20, height = 20, color = 0xFFFF0000, pulse = 400 }
end)
"#;

const TIMER: &str = r#"
local left = 0

astral.ui.insert({ id = "message.content:" }, fn()
	return { type = "view", width = 20, height = 20, color = 0xFFFF0000, margin = { left, 0, 0, 0 } }
end)

astral.time.every(100, fn()
	left = (left + 4) % 40
	astral.ui.refresh()
end)
"#;

#[test]
fn a_badge_moved_by_a_timer_is_reported() {
    let moved = moved_by("timer", TIMER, true, 2000);
    assert!(moved.reduced);
    assert_eq!(moved.found.len(), 1, "{moved:?}");
    assert_eq!(moved.found[0].ways, [Way::Slides]);
    assert_eq!(moved.found[0].addon, PLUGIN);
    assert!(moved.found[0].offset.is_some());
}

#[test]
fn a_guarded_timer_rests() {
    let guarded = resting_timers(TIMER);
    assert_eq!(guarded.len(), 1);
    assert_eq!(guarded[0].line, 8);
    let rested = moved_by("guarded", &guarded[0].source, true, 2000);
    assert_eq!(rested.found, []);
}

#[test]
fn astrals_own_loop_stops_by_itself() {
    assert_eq!(moved_by("loop", LOOP, true, 2000).found, []);
}

#[test]
fn a_short_entrance_is_fine() {
    let entrance = LOOP.replace("pulse = 400", "animate = { opacity = 0, duration = 3000 }");
    assert_eq!(moved_by("entrance", &entrance, false, 6000).found, []);
}

#[test]
fn an_endless_loop_gets_a_note() {
    let endless = moved_by("endless", LOOP, false, 6000);
    assert!(!endless.reduced);
    assert_eq!(endless.found[0].ways, [Way::Fades], "{endless:?}");
}

#[test]
fn a_named_timer_is_guarded_where_it_is_defined() {
    let source = "local fn poll(value)\n\tprint(value)\nend\nastral.time.every(100, poll)\n";

    assert_eq!(
        resting_timers(source)[0].source,
        "local fn poll(value)\n\tlocal screen = astral.ui.screen()\n\tif screen and screen.reduced_motion then return end\n\tprint(value)\nend\nastral.time.every(100, poll)\n"
    );
}

fn caught_up(name: &str, source: &str) -> CatchUp {
    let (mut simulator, root) = phone_with(name, source, &json!({}), |_| Value::Null);
    simulator.fall_behind().expect("people who write");

    for step in 1..=10 {
        std::thread::sleep(Duration::from_millis(STEP_MS));
        simulator.tick(NOW_MS + (step * STEP_MS) as f64);
    }

    let caught = simulator.catch_up().expect("a chat");
    let _ = std::fs::remove_dir_all(root);

    caught
}

#[test]
fn an_addon_that_draws_nothing_costs_no_swipe() {
    let caught = caught_up("nothing", "astral.log(\"here\")\n");

    assert!(caught.messages >= MESSAGES, "{caught:?}");
    assert!(caught.swipes_before > 5, "{caught:?}");
    assert_eq!(caught.swipes, caught.swipes_before);
    assert_eq!(caught.taller, []);
}

#[test]
fn a_row_under_every_message_costs_swipes_and_is_named() {
    let row = "astral.ui.insert({ id = \"message.content:\" }, fn()\n\treturn { type = \"view\", width = 20, height = 18, color = 0xFFFF0000 }\nend)\n";
    let caught = caught_up("row", row);

    assert!(caught.swipes > caught.swipes_before, "{caught:?}");
    assert!(caught.shown < caught.shown_before);
    assert_eq!(caught.taller.len(), 1);
    assert_eq!(caught.taller[0].addon, PLUGIN);
    assert!(caught.taller[0].messages >= MESSAGES, "{caught:?}");
    assert!((caught.taller[0].points - 18.0).abs() < 1.0, "{caught:?}");
}

fn coloured(shades: &str) -> String {
    format!(
        "local shades = {shades}\nlocal known, count = {{}}, 0\nastral.ui.patch({{ id = \"message.author:\", type = \"text\" }}, fn(node)\n\tif not node.author_id then\n\t\treturn nil\n\tend\n\tif not known[node.author_id] then\n\t\tcount += 1\n\t\tknown[node.author_id] = count\n\tend\n\treturn {{ text_color = shades(known[node.author_id]) }}\nend)\n"
    )
}

fn pairs_alike(name: &str, shades: &str) -> usize {
    let (mut simulator, root) = phone_with(name, &coloured(shades), &json!({}), |_| Value::Null);

    for step in 1..=10 {
        std::thread::sleep(Duration::from_millis(STEP_MS));
        simulator.tick(NOW_MS + (step * STEP_MS) as f64);
    }

    let found = simulator.look_alike();
    let _ = std::fs::remove_dir_all(root);
    assert!(found.iter().all(|pair| pair.addon == PLUGIN), "{found:?}");

    found.len()
}

#[test]
fn people_in_colours_a_shade_apart_are_told() {
    assert!(pairs_alike("shades", "|nth| -> 0xFF4080C0 + nth") > 0);
}

#[test]
fn people_in_clear_colours_are_not_told() {
    assert_eq!(
        pairs_alike(
            "clear",
            "|nth| -> ({ 0xFFFF0000, 0xFF00FF00, 0xFF4040FF, 0xFFFFFF00, 0xFFFF00FF, 0xFF00FFFF, 0xFFFFFFFF, 0xFF808080 })[nth]"
        ),
        0
    );
}

#[test]
fn people_who_share_a_colour_are_not_told() {
    assert_eq!(pairs_alike("shared", "|nth| -> 0xFF4080C0"), 0);
}
