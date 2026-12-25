use std::time::{Duration, Instant};

use astral_lua::api::Mode;
use astral_lua::debugger::handle;
use astral_lua::sandbox::Sandbox;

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
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    assert!(sandbox.load(SOURCE, b"probe", Mode::Text).is_none());
    assert!(sandbox.call(0, 1).is_none());

    sandbox.lua().to_integer(-1)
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

const LOOP: &[u8] = b"local total = 0
for index = 1, 6 do
  total += index
end
return total
";

fn run_loop() -> i64 {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    assert!(sandbox.load(LOOP, b"loop", Mode::Text).is_none());
    assert!(sandbox.call(0, 1).is_none());

    sandbox.lua().to_integer(-1)
}

fn value_of(expression: &str) -> Value {
    command("evaluate", json!({ "frame": 0, "expression": expression }))
}

/// Runs the loop with one breakpoint, and gives `index` at each stop with what went wrong there.
fn stops(breakpoint: &Value) -> Vec<(String, Option<String>)> {
    command("attach", json!({}));
    let reply = command(
        "breakpoints",
        json!({ "chunk": "loop", "breakpoints": [breakpoint] }),
    );
    assert_eq!(reply["problems"], json!([]));
    let worker = std::thread::spawn(run_loop);
    let mut found = Vec::new();

    while !worker.is_finished() {
        let state = command("state", json!({}));

        if state["paused"] == json!(true) {
            found.push((
                value_of("index")["value"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                state["problem"].as_str().map(str::to_owned),
            ));
            command("continue", json!({}));
        }

        std::thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(worker.join().expect("loop"), 21);
    command("detach", json!({}));
    found
}

fn places(found: &[(String, Option<String>)]) -> Vec<&str> {
    found.iter().map(|(index, _)| index.as_str()).collect()
}

#[test]
fn a_breakpoint_can_wait_for_a_condition_and_a_count() {
    let _debugger = DEBUGGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let condition = stops(&json!({ "line": 3, "condition": "index % 2 == 0 and total > 2" }));
    assert_eq!(places(&condition), ["4", "6"]);
    assert!(condition.iter().all(|(_, problem)| problem.is_none()));

    assert_eq!(
        places(&stops(&json!({ "line": 3, "hitCondition": "4" }))),
        ["4"]
    );
    assert_eq!(
        places(&stops(&json!({ "line": 3, "hitCondition": ">= 5" }))),
        ["5", "6"]
    );
    assert_eq!(
        places(&stops(
            &json!({ "line": 3, "condition": "index > 1", "hitCondition": "% 2" })
        )),
        ["3", "5"]
    );
    assert_eq!(stops(&json!({ "line": 3, "logMessage": "at {index}" })), []);
}

#[test]
fn a_condition_that_fails_or_never_ends_stops_and_says_why() {
    let _debugger = DEBUGGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    for (condition, problem) in [
        ("missing.field", "attempt to index"),
        ("index ==", "Failed to compile"),
        (
            "(function() while true do end end)()",
            "stopped after 50 ms",
        ),
    ] {
        let found = stops(&json!({ "line": 3, "condition": condition }));
        assert_eq!(found.len(), 6, "{condition}");
        assert!(
            found
                .iter()
                .all(|(_, found)| found.as_ref().is_some_and(|found| found.contains(problem))),
            "{found:?}"
        );
    }

    let reply = command(
        "breakpoints",
        json!({ "chunk": "loop", "lines": [3], "breakpoints": [{ "line": 3, "hitCondition": "often" }] }),
    );
    assert_eq!(reply["lines"], json!([]));
    assert_eq!(reply["problems"][0]["line"], 3);
}
