use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use astral_phone::{Setup, Simulator};
use serde_json::{Value, json};

const PLUGIN: &str = "studio.live";
const NOW_MS: f64 = 1_790_000_000_000.0;
const SOURCE: &str = r#"local helper = require("lib.helper")
local account = { token = "abc123" }
local password = "hunter2"
local seen = 0

local fn on_typing(event)
	local who = event.data.user_id
	local total = helper.add(#who, 2)
	seen += 1
	print(helper.same(helper.same(total)), seen)
	return total
end

print(account.token .. password)
astral.events.on(astral.Event.Gateway, on_typing, { "TYPING_START" })
"#;
const HELPER: &str = "local fn add(left, right)
	local sum = left + right
	return sum
end

local fn same(value)
	return value
end

return { add = add, same = same }
";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str, source: &str) -> Folder {
        let root = std::env::temp_dir().join(format!("astral-live-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plugin = root.join("plugins").join(PLUGIN);
        std::fs::create_dir_all(plugin.join("lib")).expect("a folder");
        std::fs::write(
            root.join("settings.toml"),
            "[astral]\ndeveloper-mode = true\n",
        )
        .expect("settings");
        std::fs::write(
            plugin.join("manifest.toml"),
            format!(
                "schema = 1\nid = \"{PLUGIN}\"\nname = \"Live\"\nversion = \"1.0.0\"\ndescription = \"Shows values.\"\nmain = \"main.lua\"\npermissions = [\"events.gateway\"]\n\n[[authors]]\nname = \"adrian\"\nid = \"224617799434108928\"\n"
            ),
        )
        .expect("a manifest");
        std::fs::write(plugin.join("main.lua"), source).expect("a plugin");
        std::fs::write(plugin.join("lib/helper.lua"), HELPER).expect("a module");

        Folder(root)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn phone(root: &Path) -> Simulator {
    let setup: Setup = serde_json::from_value(json!({
        "root": root.to_string_lossy(), "version": "9.0.0", "now_ms": NOW_MS, "scene": "lounge",
        "watch": PLUGIN,
    }))
    .expect("a setup");
    let mut simulator = Simulator::start(setup, |_| Value::Null).expect("a phone");
    simulator.boot();
    simulator.tick(NOW_MS);

    simulator
}

fn ask(simulator: &mut Simulator, request: &Value) -> Value {
    simulator.dev(&json!({ "method": "POST", "route": "/instrument", "body": request.to_string() }))
        ["body"]
        .clone()
}

fn types(simulator: &mut Simulator, user: &str) {
    simulator.gateway(
        json!({ "op": 0, "t": "TYPING_START", "d": { "channel_id": "5", "user_id": user } }),
    );
    simulator.tick(NOW_MS);
}

fn line<'a>(answer: &'a Value, chunk: &str, line: u64) -> &'a Value {
    answer["lines"]
        .as_array()
        .and_then(|lines| {
            lines
                .iter()
                .find(|found| found["chunk"] == chunk && found["line"] == line)
        })
        .unwrap_or_else(|| panic!("no {chunk}:{line} in {answer:#}"))
}

fn text(values: &Value) -> String {
    values
        .as_array()
        .into_iter()
        .flatten()
        .map(|value| {
            format!(
                "{}={}",
                value["name"].as_str().unwrap_or_default(),
                value["value"].as_str().unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn every_line_keeps_its_last_values_and_how_often_it_ran() {
    let _only = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = Folder::new("last", SOURCE);
    let mut simulator = phone(&folder.0);
    let started = ask(&mut simulator, &json!({ "command": "values", "seen": 0 }));
    assert_eq!(started["restarted"], true);
    assert_eq!(
        text(&line(&started, PLUGIN, 2)["values"]),
        "account={ token = hidden }"
    );
    assert_eq!(
        text(&line(&started, PLUGIN, 3)["values"]),
        "password=hidden"
    );

    types(&mut simulator, "777");
    types(&mut simulator, "12345");
    let used = ask(
        &mut simulator,
        &json!({ "command": "values", "seen": started["revision"] }),
    );
    assert_eq!(used["restarted"], false);
    let total = line(&used, PLUGIN, 8);
    assert_eq!(total["runs"], 2);
    assert_eq!(text(&total["values"]), "total=7 who=\"12345\"");
    assert_eq!(text(&line(&used, PLUGIN, 9)["values"]), "seen=2");
    assert_eq!(line(&used, PLUGIN, 10)["runs"], 2);
    let helper = format!("{PLUGIN}/lib.helper");
    assert_eq!(
        text(&line(&used, &helper, 2)["values"]),
        "sum=7 right=2 left=5"
    );
    let earlier = ask(
        &mut simulator,
        &json!({ "command": "earlier", "chunk": PLUGIN, "line": 8 }),
    );
    assert_eq!(earlier[0]["run"], 1);
    assert_eq!(text(&earlier[0]["values"]), "total=5 who=\"777\"");

    let same = ask(
        &mut simulator,
        &json!({ "command": "values", "seen": used["revision"] }),
    );
    assert_eq!(same["lines"], json!([]));
    ask(&mut simulator, &json!({ "command": "unwatch" }));
    let stopped = ask(&mut simulator, &json!({ "command": "values", "seen": 0 }));
    assert_eq!(stopped["watching"], false);
}

#[test]
fn a_long_loop_keeps_only_a_few_values() {
    let _only = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let folder = Folder::new(
        "loop",
        "local total = 0\nfor index = 1, 30000 do\n\ttotal += index % 3\nend\nprint(total)\n",
    );
    let mut simulator = phone(&folder.0);
    let values = ask(&mut simulator, &json!({ "command": "values", "seen": 0 }));
    let inside = line(&values, PLUGIN, 3);
    assert_eq!(inside["runs"], 30000);
    assert_eq!(text(&inside["values"]), "index=30000 total=30000");
    let earlier = ask(
        &mut simulator,
        &json!({ "command": "earlier", "chunk": PLUGIN, "line": 3 }),
    );
    assert_eq!(earlier.as_array().map(Vec::len), Some(20));
    ask(&mut simulator, &json!({ "command": "unwatch" }));
}
