use astral_lua::api::Mode;
use astral_lua::sandbox::Sandbox;
use serde_json::{Value, json};

fn run(sandbox: &mut Sandbox, source: &str) -> Option<String> {
    sandbox
        .load(source.as_bytes(), b"test", Mode::Text)
        .or_else(|| sandbox.call(0, 1))
        .map(|error| String::from_utf8_lossy(&error).into_owned())
}

#[test]
fn sandbox_hides_unsafe_globals_and_limits_work() {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    let hidden =
        "return load == nil and require == nil and os == nil and io == nil and string ~= nil";
    assert_eq!(run(&mut sandbox, hidden), None);
    assert!(sandbox.lua().to_bool(-1));
    sandbox.lua().pop(1);
    let error = run(&mut sandbox, "while true do end").expect("budget error");
    assert!(error.contains("instruction budget"), "{error}");
    assert!(sandbox.memory() > 0);
    let mut tight = Sandbox::new(64 << 10, 40, 5000);
    let error = run(
        &mut tight,
        "local t = {} for i = 1, 100000 do t[i] = tostring(i) end",
    )
    .expect("memory error");
    assert!(error.contains("memory"), "{error}");
}

fn answer(sandbox: &mut Sandbox, source: &str) -> Option<Value> {
    assert_eq!(run(sandbox, source), None);
    let answer = sandbox.lua().to_json(-1, 0);
    sandbox.lua().pop(1);

    answer
}

#[test]
fn json_round_trips_through_lua() {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    let value = json!({"name": "astral", "count": 3, "ratio": 0.5, "on": true, "list": [1, 2, {"deep": "x"}], "empty": []});
    sandbox.lua().push_json(&value, 0);
    assert_eq!(sandbox.lua().to_json(-1, 0), Some(value));
    sandbox.lua().pop(1);
    assert!(answer(&mut sandbox, "return {1, nil, 3}").is_some());
    assert_eq!(answer(&mut sandbox, "return {[true] = 1}"), None);
    let deep = "local t = {} local c = t for i = 1, 40 do c.x = {} c = c.x end return t";
    assert_eq!(answer(&mut sandbox, deep), None);
}

#[test]
fn oversized_json_is_refused_instead_of_aborting() {
    let mut sandbox = Sandbox::new(256 << 10, 40, 5000);
    let lua = sandbox.lua();
    let rows: Vec<Value> = (0..20_000)
        .map(|index| json!({ "id": index.to_string(), "name": "x".repeat(32) }))
        .collect();
    let top = lua.top();
    assert!(!lua.push_json_protected(&Value::Array(rows), 0));
    assert_eq!(lua.top(), top);
    assert!(lua.push_json_protected(&json!({ "small": true }), 0));
    assert_eq!(lua.to_json(-1, 0), Some(json!({ "small": true })));
}

#[test]
fn sandboxes_run_the_prelude_from_one_copy() {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    let before = sandbox.memory();
    assert_eq!(sandbox.load_prelude(), None);
    assert!(sandbox.lua().is_function(-1));
    let grown = sandbox.memory().saturating_sub(before);
    assert!(grown < 1 << 10, "{grown}");
}
