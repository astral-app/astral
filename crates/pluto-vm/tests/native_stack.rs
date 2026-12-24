use std::cell::RefCell;
use std::rc::Rc;

use astral_pluto_vm::{Value, Vm, display, run_to_string};

const SMALLEST_THREAD: usize = 512 * 1024;
const LEVELS: usize = 80;

const NESTED: [(&str, &str); 7] = [
    (
        "sort",
        "local function f() table.sort({ 1, 2 }, function() f() return false end) end",
    ),
    ("gsub", "local function f() (\"a\"):gsub(\"a\", f) end"),
    (
        "__index",
        "local t = {} setmetatable(t, { __index = function() return t.x end }) local function f() return t.x end",
    ),
    (
        "__add",
        "local t = {} setmetatable(t, { __add = function() return t + 1 end }) local function f() return t + 1 end",
    ),
    (
        "__close",
        "local function f() local c <close> = setmetatable({}, { __close = function() f() end }) end",
    ),
    (
        "tostring",
        "local t = {} setmetatable(t, { __tostring = function() return tostring(t) end }) local function f() return tostring(t) end",
    ),
    (
        "coroutine",
        "local function f() local ok, e = coroutine.resume(coroutine.create(f)) if !ok then error(e, 0) end end",
    ),
];

fn on_thread<T: Send + 'static>(size: usize, work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(size)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the thread finishes")
}

#[test]
fn endless_calls_through_native_functions_are_an_error_on_a_small_stack() {
    for (name, source) in NESTED {
        let script = format!(
            "{source} local ok, e = pcall(f) print(ok, tostring(e):find(\"stack overflow\", 1, true) != nil, e)\nprint(select(2, pcall(string.rep, \"x\", 3)))"
        );
        let printed = on_thread(SMALLEST_THREAD, move || {
            run_to_string(script.as_bytes(), "=nested")
        });
        assert!(
            printed.starts_with("false\ttrue") && printed.ends_with("xxx\n"),
            "{name}: {printed}"
        );
    }
}

#[test]
fn a_level_of_native_calls_is_measured() {
    let deepest = on_thread(64 * 1024 * 1024, || {
        let places = Rc::new(RefCell::new(Vec::new()));
        let kept = places.clone();
        let mut vm = Vm::new();
        vm.set_global(
            "mark",
            Value::native("mark", move |_, _| {
                let marker = 0u8;
                kept.borrow_mut().push(std::ptr::from_ref(&marker).addr());
                Ok(Vec::new())
            }),
        );
        let source = format!(
            "local n = 0 local function f() mark() n += 1 if n < {LEVELS} then (\"a\"):gsub(\"a\", f) end end f()"
        );
        let outcome = vm.run(source.as_bytes(), "=levels");
        assert_eq!(outcome.err().map(|error| display(&error.value())), None);
        let places = places.borrow();
        places[0].abs_diff(places[LEVELS - 1]) / (LEVELS - 1)
    });

    println!("{deepest} bytes of stack for each level");
    assert!(deepest > 0);
}
