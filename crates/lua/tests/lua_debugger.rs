use std::time::{Duration, Instant};

use astral_lua::api as lua;
use astral_lua::debugger::handle;

use astral_lua::sandbox::{
    astral_lua_sandbox_free, astral_lua_sandbox_new, astral_lua_sandbox_state,
};

use serde_json::{Value, json};

static DEBUGGER: std::sync::Mutex<()> = std::sync::Mutex::new(());

const SOURCE: &[u8] = b"local scale = 2
local function add(left, right)
  local total = left + right
  return total * scale
end
local result = add(3, 4)
return result
";

fn command(name: &str, extra: Value) -> Value {
    let mut request = extra;
    request["command"] = json!(name);

    handle(&request)
}

fn wait_for_pause() -> Value {
    let started = Instant::now();

    loop {
        let state = command("state", json!({}));

        if state["paused"] == json!(true) || started.elapsed() > Duration::from_secs(5) {
            return state;
        }

        std::thread::sleep(Duration::from_millis(10));
    }
}

fn run_probe() -> i64 {
    let sandbox = astral_lua_sandbox_new(8 << 20, 40, 5000);

    let result = unsafe {
        assert!((*sandbox).load(SOURCE, b"probe", b"t\0").is_none());
        assert!((*sandbox).call(0, 1).is_none());
        lua::to_integer(astral_lua_sandbox_state(sandbox), -1)
    };

    unsafe { astral_lua_sandbox_free(sandbox) };

    result
}

fn names(variables: &Value) -> Vec<String> {
    variables
        .as_array()
        .into_iter()
        .flatten()
        .map(|variable| {
            format!(
                "{}={}",
                variable["name"].as_str().unwrap_or_default(),
                variable["value"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

#[test]
fn pauses_at_breakpoints_and_inspects_the_frame() {
    let _debugger = DEBUGGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    command("attach", json!({}));
    command("breakpoints", json!({ "chunk": "probe", "lines": [4] }));
    let worker = std::thread::spawn(run_probe);
    let paused = wait_for_pause();
    assert_eq!(paused["chunk"], "probe");
    assert_eq!(paused["line"], 4);
    assert_eq!(paused["reason"], "breakpoint");
    let first = paused["pause"].as_u64().expect("pause number");
    let stack = command("stack", json!({}));
    assert_eq!(stack[0]["line"], 4);
    assert_eq!(stack[0]["name"], "add");
    let scopes = command("scopes", json!({ "frame": 0 }));
    let locals = names(&command(
        "variables",
        json!({ "reference": scopes[0]["reference"] }),
    ));
    assert_eq!(locals, ["left=3", "right=4", "total=7"]);
    let upvalues = names(&command(
        "variables",
        json!({ "reference": scopes[1]["reference"] }),
    ));
    assert!(upvalues.contains(&"scale=2".to_owned()));
    assert_eq!(
        command(
            "evaluate",
            json!({ "frame": 0, "expression": "total * scale + 1" })
        )["value"],
        "15"
    );
    let table = command(
        "evaluate",
        json!({ "frame": 0, "expression": "{ answer = total }" }),
    );
    assert_eq!(
        names(&command(
            "variables",
            json!({ "reference": table["reference"] })
        )),
        ["answer=7"]
    );
    command("stepOut", json!({}));
    let stepped = wait_for_pause();
    assert_eq!(stepped["line"], 7);
    assert!(stepped["pause"].as_u64() > Some(first));
    command("detach", json!({}));
    assert_eq!(worker.join().expect("probe"), 14);
}

#[test]
fn runs_freely_without_breakpoints() {
    let _debugger = DEBUGGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    command("attach", json!({}));
    assert_eq!(run_probe(), 14);
    command("detach", json!({}));
    assert_eq!(
        command("stack", json!({}))["error"],
        "the plugins are not paused"
    );
}
