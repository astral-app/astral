use std::cell::Cell;
use std::rc::Rc;

use astral_pluto_vm::{Error, HookMask, Vm};

const SLICE: u32 = 1000;

fn run_counting(source: &str, slices: u32) -> (Result<(), String>, u32) {
    let mut vm = Vm::new();
    let spent = Rc::new(Cell::new(0));
    let counted = spent.clone();

    let mask = HookMask {
        count: SLICE,
        lines: false,
    };

    vm.set_hook(
        Some(Rc::new(move |_, _| {
            counted.set(counted.get() + 1);

            if counted.get() > slices {
                return Err(Error::message("budget spent"));
            }

            Ok(())
        })),
        mask,
    );
    let outcome = vm
        .run(source.as_bytes(), "=budget")
        .map(|_| ())
        .map_err(|error| {
            String::from_utf8_lossy(&error.value().as_bytes().unwrap_or_default()).into_owned()
        });

    (outcome, spent.get())
}

#[test]
fn a_loop_over_an_iterator_costs_what_its_calls_cost() {
    let branches = "if k == 0 then t = t + 1 t = t + 1 t = t + 1 t = t + 1 end ".repeat(20);
    let source = format!(
        "local l, t = {{}}, 0 for i = 1, 2000 do l[i] = i end for r = 1, 10 do for k in ipairs(l) do {branches} end end"
    );
    let (outcome, slices) = run_counting(&source, 1000);
    outcome.expect("the loop ends");
    assert!(slices < 100, "{slices}");
}

#[test]
fn stops_every_kind_of_endless_loop() {
    for source in [
        "while true do end",
        "repeat local x = 1 until false",
        "local i = 0 repeat i = i + 1 until i < 0",
        "for i = 1, math.maxinteger do end",
        "for i = 1, math.huge do local x = i end",
        "local t = 0 for i = 1, math.maxinteger do t = t + i end",
        "::again:: goto again",
        "local function again() return again() end again()",
        "local function f() end while true do f() end",
        "while true do type(1) end",
        "while true do pcall(function() end) end",
        "local t = setmetatable({}, { __index = function() return 1 end }) while true do local x = t.a end",
        "while true do for k, v in pairs({ 1, 2, 3 }) do end end",
        "for _ in function() return 1 end do end",
        "for _ in tostring, 1, 1 do end",
        "while true do local x = ('a'):upper() .. 1 end",
        "local co = coroutine.wrap(function() while true do end end) co()",
    ] {
        let (outcome, _) = run_counting(source, 20);
        let message = outcome.expect_err(source);
        assert!(message.contains("budget spent"), "{source}: {message}");
    }
}

#[test]
fn an_error_from_the_budget_reaches_pcall_and_the_next_slice_still_counts() {
    let (outcome, spent) = run_counting(
        "local ok = pcall(function() while true do end end) assert(not ok) while true do end",
        5,
    );
    assert!(outcome.is_err());
    assert_eq!(spent, 7);
}

#[test]
fn charges_loops_by_the_instructions_they_run() {
    let (outcome, spent) = run_counting("local t = 0 for i = 1, 100000 do t = t + i end", 10_000);
    assert_eq!(outcome, Ok(()));
    assert!((100..=400).contains(&spent), "{spent} slices");
}

#[test]
fn short_work_never_reaches_the_hook() {
    let (outcome, spent) = run_counting("local t = {} for i = 1, 20 do t[i] = type(i) end", 0);
    assert_eq!((outcome, spent), (Ok(()), 0));
}

#[test]
fn quick_answers_match_the_full_functions() {
    let source = r##"
        local names = { "nil", "boolean", "number", "string", "table", "function", "thread" }
        local values = { false, true, 1.5, "a", {}, print, coroutine.create(print) }
        assert(type(nil) == "nil")
        for i = 2, #names do assert(type(values[i]) == names[i]) end
        assert(not pcall(type))
        assert(select("#") == 0 and select("#", nil, nil) == 2 and select(2, "a", "b") == "b")
        assert(select(-1, 1, 2, 3) == 3 and not pcall(select, 0))
        assert(tonumber(5) == 5 and tonumber("0x10") == 16 and tonumber("z", 36) == 35 and tonumber({}) == nil)
        assert(rawlen("abc") == 3 and rawlen({ 1, 2 }) == 2 and not pcall(rawlen, 1))
        assert(rawget({ a = 1 }, "a") == 1 and rawequal("a", "a") and not rawequal(1, 2))
        assert(not pcall(rawequal, 1) and not pcall(rawget, 1, 2))
        local first, second = type(1), type("")
        assert(first == "number" and second == "string")
        local packed = { type(1) }
        assert(#packed == 1 and packed[1] == "number")
    "##;
    assert_eq!(run_counting(source, 100).0, Ok(()));
}

#[test]
fn a_loop_that_starts_the_script_is_stopped_on_its_own_line() {
    let mut vm = Vm::new();
    let line = Rc::new(Cell::new(0));
    let seen = line.clone();

    let mask = HookMask {
        count: SLICE,
        lines: false,
    };

    vm.set_hook(
        Some(Rc::new(move |vm, _| {
            seen.set(vm.frame_info(0).map_or(-1, |frame| frame.current_line));
            Err(Error::message("budget spent"))
        })),
        mask,
    );

    assert!(vm.run(b"while true do end", "=budget").is_err());
    assert_eq!(line.get(), 1);
}

#[test]
fn repeating_nothing_is_done_at_once() {
    let source = r#"assert(string.rep("", math.maxinteger) == "") assert(string.rep("", math.maxinteger, "") == "")"#;

    assert_eq!(run_counting(source, 1).0, Ok(()));
}
