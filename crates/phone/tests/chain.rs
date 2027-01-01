use astral_core::lua::host;
use astral_phone::chain::{Chain, chain};
use astral_phone::{Cause, Setup, Simulator};
use serde_json::{Value, json};

const PLUGIN: &str = "studio.chain";
const NOW_MS: f64 = 1_790_000_000_000.0;

const SOURCE: &str = r#"
local shown = nil

astral.ui.insert({ id = "message.content:" }, fn()
    return shown and { type = "text", text = shown }
end)

astral.events.on("gateway", fn(event)
    if event.data.user_id == "ask" then
        astral.time.after(200, fn()
            shown = "answered"
            astral.ui.refresh()
        end)
    else
        astral.log("another")
    end
end, { "TYPING_START" })
"#;

fn add_screen(simulator: &mut Simulator, name: &str) {
    let path = format!(
        "{}/../../apps/web/screens/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    simulator
        .add_screen(name, &std::fs::read(path).expect("a capture"))
        .expect("a screen");
}

fn settle(simulator: &mut Simulator, now_ms: &mut f64) {
    for _ in 0..8 {
        *now_ms += 50.0;
        let tick = simulator.tick(*now_ms);

        for load in tick
            .effects
            .iter()
            .filter(|effect| effect["kind"] == "load")
        {
            add_screen(simulator, load["name"].as_str().expect("a name"));
        }
    }
}

fn happens(simulator: &mut Simulator, who: &str) -> u64 {
    simulator.gateway(json!({ "op": 0, "t": "TYPING_START", "d": { "user_id": who } }));

    simulator
        .journal()
        .moments()
        .filter(|moment| matches!(moment.cause, Cause::Gateway { .. }))
        .last()
        .expect("a moment")
        .id
}

fn lines(chain: &Chain) -> Vec<(usize, &str, &str)> {
    chain
        .steps
        .iter()
        .map(|step| (step.depth, step.kind.as_str(), step.text.as_str()))
        .collect()
}

#[test]
fn a_moment_lists_what_it_led_to_and_not_what_another_did() {
    let root = std::env::temp_dir().join(format!("astral-chain-{}", std::process::id()));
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
        format!("schema = 1\nid = \"{PLUGIN}\"\nname = \"Chain\"\nversion = \"1.0.0\"\ndescription = \"Answers later.\"\nmain = \"main.lua\"\npermissions = [\"events.gateway\", \"ui.insert\"]\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"),
    )
    .expect("a manifest");
    std::fs::write(folder.join("main.lua"), SOURCE).expect("a plugin");
    host::activity::record(true);
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
    simulator.keep_journal(true);
    add_screen(&mut simulator, "flow");
    simulator.boot();
    let mut now_ms = NOW_MS;
    settle(&mut simulator, &mut now_ms);

    let first = happens(&mut simulator, "ask");
    let second = happens(&mut simulator, "other");
    std::thread::sleep(std::time::Duration::from_millis(400));
    settle(&mut simulator, &mut now_ms);

    let journal = simulator.journal();
    let asked = chain(journal, first);
    let other = chain(journal, second);
    let changed_later: Vec<u64> = journal
        .moments()
        .filter(|moment| moment.id > first)
        .filter_map(|moment| chain(journal, moment.id).origin)
        .collect();
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(
        lines(&asked),
        [
            (1, "run", "gateway"),
            (2, "call", "time.after(200, \"<function>\")"),
            (3, "run", "timer"),
            (4, "call", "ui.refresh()"),
            (5, "run", "node insert ×8"),
            (5, "redraw", "astral drew 51 parts again, 16 changed"),
            (5, "screen", "8 changed on the screen"),
        ]
    );
    assert!(asked.steps[1].took_ms >= 190.0);
    assert_eq!(
        lines(&other),
        [(1, "run", "gateway"), (2, "log", "another")]
    );
    assert_eq!(changed_later, [first]);
}
