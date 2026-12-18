use astral_lua::instrument::handle;
use astral_lua::sandbox::{astral_lua_sandbox_free, astral_lua_sandbox_new};

use serde_json::{Value, json};

static INSTRUMENTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

const SOURCE: &[u8] = b"local function busy(count)
  local total = 0
  for index = 1, count do
    total = total + index % 7
  end
  return total
end
local function outer()
  local result = busy(200000)
  return result
end
local value = outer()
return value
";

fn run(source: &[u8]) {
    let sandbox = astral_lua_sandbox_new(8 << 20, 1000, 5000);

    unsafe {
        assert!((*sandbox).load(source, b"probe", b"t\0").is_none());
        assert!((*sandbox).call(0, 1).is_none());
        astral_lua_sandbox_free(sandbox);
    }
}

fn function<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["functions"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["name"] == name))
        .unwrap_or_else(|| panic!("no {name} in {report}"))
}

#[test]
fn profiling_finds_the_busy_function_and_the_lines_that_ran() {
    let _only = INSTRUMENTS.lock();
    assert_eq!(handle(&json!({ "command": "start" })), json!({}));
    run(SOURCE);
    let report = handle(&json!({ "command": "stop" }));

    let samples = report["samples"].as_u64().unwrap_or_default();
    assert!(samples > 10, "{report}");

    let busy = function(&report, "busy");
    assert_eq!(
        (&busy["chunk"], &busy["line"]),
        (&json!("probe"), &json!(1))
    );
    assert!(busy["self"].as_u64().unwrap_or_default() * 10 >= samples * 9);
    assert!(
        function(&report, "outer")["total"]
            .as_u64()
            .unwrap_or_default()
            * 10
            >= samples * 9
    );
    assert_eq!(report["lines"][0]["chunk"], "probe");

    let coverage = &report["coverage"]["probe"];
    assert!(
        coverage["4"].as_u64().unwrap_or_default() >= 200_000,
        "{coverage}"
    );
    assert_eq!(coverage["13"], 1);
    assert!(coverage.get("14").is_none());

    let memory = report["memory"].as_array().cloned().unwrap_or_default();
    assert!(!memory.is_empty());
    assert!(
        memory
            .iter()
            .all(|sample| sample["plugin"] == "probe" && sample["bytes"].as_u64() > Some(0))
    );
}

#[test]
fn nothing_is_measured_unless_started() {
    let _only = INSTRUMENTS.lock();
    run(SOURCE);
    assert!(handle(&json!({ "command": "stop" }))["error"].is_string());
    assert!(handle(&json!({ "command": "pause" }))["error"].is_string());
}
