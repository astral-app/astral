use std::cell::{Cell, RefCell};
use std::rc::Rc;

use astral_pluto_vm::{HookMask, Kind, Userdata, Value, Vm};

const LIMIT: usize = 4 << 20;
const HOLD: &str = "held = {} for i = 1, 16 do held[i] = string.rep('x', 1000000) .. i end";
const IS_SMALL: &str = "return collectgarbage('count') < 1000";

fn limited() -> Vm {
    let mut vm = Vm::new();
    vm.set_memory_limit(LIMIT);
    vm.set_hook(
        Some(Rc::new(|_: &mut Vm, _| Ok(()))),
        HookMask {
            count: 1000,
            lines: false,
        },
    );
    vm
}

fn outcome(vm: &mut Vm, source: &str) -> String {
    match vm.run(source.as_bytes(), "=memory") {
        Ok(results) => results
            .iter()
            .map(astral_pluto_vm::display)
            .collect::<Vec<_>>()
            .join(" "),
        Err(error) => format!("error: {}", astral_pluto_vm::display(&error.value())),
    }
}

#[test]
fn growing_past_the_limit_raises_an_error_that_can_be_caught() {
    for body in [
        "local s = 'x' while true do s = s .. s end",
        "local t = {} for i = 1, 1e9 do t[i] = i end",
        "local t = {} for i = 1, 1e9 do t[i] = {} end",
        "local t = {} for i = 1, 1e9 do t['k' .. i] = true end",
        "local t = {} for i = 1, 1e9 do t[i] = function() return i end end",
        "local t = {} for i = 1, 1e9 do t[i] = coroutine.create(print) end",
        "local t, s = {}, string.rep('y', 5000) for i = 1, 1e9 do t[i] = s:sub(1, -2) end",
        "return string.rep('x', 1 << 30)",
        "local s = string.rep('x', 100000) return s:gsub('x', s)",
        "local s = string.rep('x', 100000) return s:replace('x', s)",
        "local s, t = string.rep('x', 1000000), {} for i = 1, 100 do t[i] = s end return table.concat(t)",
        "return string.pack('c1000000000', 'x')",
        "return range(1000000000)",
    ] {
        let mut vm = limited();
        let source = format!("local ok, problem = pcall(function() {body} end) return ok, problem");
        assert_eq!(
            outcome(&mut vm, &source),
            "false not enough memory",
            "{body}"
        );
        vm.collect_garbage();
        assert!(vm.memory() < LIMIT / 4, "{body} left {}", vm.memory());
        assert_eq!(
            outcome(&mut vm, "return #string.rep('x', 1000000)"),
            "1000000"
        );
    }
}

#[test]
fn garbage_does_not_count_against_the_limit() {
    let mut vm = limited();
    let source = "local total = 0
        for i = 1, 3000 do
            local text = string.rep('x', 10000)
            local loop = { text } loop.itself = loop
            total += #text
        end
        return total";
    assert_eq!(outcome(&mut vm, source), "30000000");
}

#[test]
fn a_string_shared_by_many_tables_counts_once() {
    let mut vm = limited();
    let source = "local text, list = string.rep('x', 1000000), {}
        for i = 1, 1000 do list[i] = { text } end
        collectgarbage()
        return collectgarbage('count') < 2000";
    assert_eq!(outcome(&mut vm, source), "true");
}

#[test]
fn userdata_is_finalized_once_when_nothing_points_to_it() {
    let mut vm = Vm::new();
    let finalized = Rc::new(Cell::new(0));
    let seen = finalized.clone();
    let meta = vm.new_table();
    meta.borrow_mut().set_str(
        "__gc",
        Value::native("__gc", move |_, arguments| {
            let Some(Kind::Userdata(userdata)) = arguments.first().map(Value::kind) else {
                return Ok(Vec::new());
            };

            seen.set(seen.get() + *userdata.object::<usize>().expect("weight"));
            Ok(Vec::new())
        }),
    );

    for (name, weight) in [("dropped", 1), ("kept", 100)] {
        let userdata = Rc::new(Userdata::holding::<usize>(weight));
        vm.set_userdata_metatable(&userdata, Some(meta.clone()));
        vm.set_global(name, Value::Userdata(userdata));
    }

    assert_eq!(outcome(&mut vm, "local x = dropped dropped = nil"), "");
    vm.collect_garbage();
    assert_eq!(finalized.get(), 1);
    vm.close();
    assert_eq!(finalized.get(), 101);
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn a_vm_growing_on_another_thread_does_not_count() {
    let mut vm = Vm::new();
    vm.set_global(
        "grow_elsewhere",
        Value::native("grow_elsewhere", |_, _| {
            let worker = std::thread::spawn(|| {
                let mut worker = Vm::new();
                let grown = outcome(&mut worker, HOLD);
                std::mem::forget(worker);
                grown
            });
            assert_eq!(worker.join().expect("worker finished"), "");
            Ok(Vec::new())
        }),
    );

    let source = format!("grow_elsewhere() {IS_SMALL}");
    assert_eq!(outcome(&mut vm, &source), "true");
}

#[test]
fn a_vm_called_by_another_one_keeps_its_own_count() {
    let mut vm = Vm::new();
    let inner = Rc::new(RefCell::new(Vm::new()));
    let called = inner.clone();
    vm.set_global(
        "call_inner",
        Value::native("call_inner", move |_, _| {
            assert_eq!(outcome(&mut called.borrow_mut(), HOLD), "");
            Ok(Vec::new())
        }),
    );

    let source = format!("call_inner() {IS_SMALL}");
    assert_eq!(outcome(&mut vm, &source), "true");
    assert!(inner.borrow().memory() > 3 * LIMIT);
    assert!(vm.memory() < LIMIT / 4);
}
