use std::cell::Cell;
use std::rc::Rc;

use astral_pluto_vm::{HookEvent, HookMask, Kind, Pausable, Value, Vm};

const SLICE: u32 = 500;

struct Run {
    results: Vec<Value>,
    pauses: usize,
}

fn run_task(source: &[u8], marked: bool) -> Result<Run, String> {
    let mut vm = Vm::new();
    let body = vm
        .run(source, "=task")
        .ok()
        .and_then(|results| results.into_iter().next())
        .expect("a function");
    let created = vm.create_coroutine(body);

    if marked {
        vm.mark_task(&created);
    }

    let Kind::Thread(coroutine) = created.kind() else {
        panic!("not a coroutine");
    };

    let coroutine = (*coroutine).clone();
    let pauses = Rc::new(Cell::new(0));
    let counted = pauses.clone();
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, _: HookEvent| {
            if !vm.can_preempt() {
                return Ok(());
            }

            counted.set(counted.get() + 1);
            Err(vm.preempt())
        })),
        HookMask {
            count: SLICE,
            lines: false,
        },
    );

    loop {
        let paused = pauses.get();
        let results = vm.resume(&coroutine, Vec::new()).map_err(|error| {
            String::from_utf8_lossy(&error.value().as_bytes().unwrap()).into_owned()
        })?;

        if pauses.get() == paused {
            return Ok(Run {
                results,
                pauses: paused,
            });
        }
    }
}

fn number(run: &Run) -> Option<i64> {
    run.results.first().and_then(Value::int)
}

#[test]
fn a_task_pauses_and_goes_on_with_its_registers() {
    let source = br#"return function()
        local total, words = 0, {}
        for i = 1, 20000 do total += i words[i % 7 + 1] = i end
        return total + #words
    end"#;
    let run = run_task(source, true).expect("the task finishes");
    assert_eq!(number(&run), Some(200_010_007));
    assert!(run.pauses > 10, "{}", run.pauses);
}

#[test]
fn a_task_pauses_inside_pcall_and_nested_calls() {
    let source = br#"return function()
        local function add(n) if n == 0 then return 0 end return 1 + add(n - 1) end
        local total = 0
        for _ = 1, 200 do
            local ok, sum = pcall(add, 50)
            if ok then total += sum end
        end
        local ok, problem = pcall(function() for i = 1, 5000 do if i == 4999 then error("late", 0) end end end)
        return problem == "late" and not ok and total or -1
    end"#;
    let run = run_task(source, true).expect("the task finishes");
    assert_eq!(number(&run), Some(10_000));
    assert!(run.pauses > 10, "{}", run.pauses);
}

#[test]
fn a_task_pauses_inside_metamethods_and_closing_handlers() {
    let source = br#"return function()
        local total = 0
        local function work(n) for i = 1, n do total += 1 end return n end
        local slow = setmetatable({}, {
            __index = function(_, n) return work(n) end,
            __concat = function(a, b) return work(3000) end,
            __lt = function() return work(3000) == 3000 end,
            __close = function() work(3000) end,
        })
        do
            local held <close> = slow
            total += slow[3000]
            if slow < slow then total += 1 end
            total += "a" .. "b" .. slow
        end
        return total
    end"#;
    let run = run_task(source, true).expect("the task finishes");
    assert_eq!(number(&run), Some(18_001));
    assert!(run.pauses > 10, "{}", run.pauses);
}

#[test]
fn a_task_does_not_pause_under_a_native_callback() {
    let source = br#"return function()
        local list = {}
        for i = 1, 300 do list[i] = (i * 7919) % 301 end
        table.sort(list, function(a, b) return a < b end)
        return list[1]
    end"#;
    let run = run_task(source, true).expect("the task finishes");
    assert_eq!(number(&run), Some(1));
}

#[test]
fn an_unmarked_coroutine_never_pauses() {
    let source = b"return function() local n = 0 for i = 1, 20000 do n += 1 end return n end";
    let run = run_task(source, false).expect("the coroutine finishes");
    assert_eq!((number(&run), run.pauses), (Some(20_000), 0));
}

fn pausing(source: &[u8]) -> (Vm, Rc<Cell<usize>>) {
    let mut vm = Vm::new();
    assert!(vm.run(source, "=draw").is_ok());
    let pauses = Rc::new(Cell::new(0));
    let counted = pauses.clone();
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, _: HookEvent| {
            if !vm.can_preempt() {
                return Ok(());
            }

            counted.set(counted.get() + 1);
            Err(vm.preempt())
        })),
        HookMask {
            count: SLICE,
            lines: false,
        },
    );

    (vm, pauses)
}

fn first_pause(vm: &mut Vm, function: &str, arguments: Vec<Value>) -> Value {
    let function = vm.global(function);

    match vm.call_pausable(function, arguments) {
        Ok(Pausable::Paused(rest)) => rest,
        _ => panic!("the call does not pause"),
    }
}

fn finished(vm: &mut Vm, rest: &Value) -> Result<Vec<Value>, String> {
    loop {
        match vm.resume_paused(rest) {
            Ok(Pausable::Finished(values)) => return Ok(values),
            Ok(Pausable::Paused(_)) => {}
            Err(error) => {
                return Err(
                    String::from_utf8_lossy(&error.value().as_bytes().unwrap()).into_owned()
                );
            }
        }
    }
}

fn numbers(values: &[Value]) -> Vec<Option<i64>> {
    values.iter().map(Value::int).collect()
}

#[test]
fn an_ordinary_call_goes_on_later_with_its_locals_and_captured_variables() {
    let (mut vm, pauses) = pausing(
        br#"
        function draw(limit)
            local total = 0
            local function add(value) total += value end
            for value = 1, limit do add(value) end
            return total, select(2, pcall(function()
                for value = 1, limit do add(1) end
                return total
            end))
        end"#,
    );
    let rest = first_pause(&mut vm, "draw", vec![Value::Int(4000)]);
    vm.collect_garbage();

    assert_eq!(
        numbers(&finished(&mut vm, &rest).expect("finishes")),
        [Some(8_002_000), Some(8_006_000)]
    );
    assert!(pauses.get() > 10);
}

#[test]
fn other_calls_run_while_one_is_paused() {
    let (mut vm, _) = pausing(
        br#"
        count = 0
        function draw(limit) for value = 1, limit do count += 1 end return count end
        function event() count += 1000000 return count end"#,
    );
    let first = first_pause(&mut vm, "draw", vec![Value::Int(3000)]);
    let second = first_pause(&mut vm, "draw", vec![Value::Int(2000)]);
    let event = vm.global("event");
    assert!(vm.call(event, Vec::new()).is_ok());

    assert!(finished(&mut vm, &second).is_ok());
    assert_eq!(
        numbers(&finished(&mut vm, &first).expect("finishes")),
        [Some(1_005_000)]
    );
}

#[test]
fn a_call_without_a_pause_returns_at_once_and_errors_stay_errors() {
    let (mut vm, pauses) = pausing(
        br#"
        function quick() return 7 end
        function broken() for value = 1, 3000 do end error("late", 0) end
        function yields() for value = 1, 3000 do end coroutine.yield() end"#,
    );
    let quick = vm.global("quick");

    let Ok(Pausable::Finished(values)) = vm.call_pausable(quick, Vec::new()) else {
        panic!("the call pauses");
    };

    assert_eq!((numbers(&values), pauses.get()), (vec![Some(7)], 0));

    let broken = first_pause(&mut vm, "broken", Vec::new());
    assert_eq!(finished(&mut vm, &broken).err().as_deref(), Some("late"));

    let yields = first_pause(&mut vm, "yields", Vec::new());
    assert_eq!(
        finished(&mut vm, &yields).err().as_deref(),
        Some("attempt to yield from outside a coroutine")
    );
}

#[test]
fn a_call_from_inside_another_one_runs_to_its_end() {
    let (mut vm, _) = pausing(b"function draw() for value = 1, 3000 do end return 1 end");
    let draw = vm.global("draw");
    let nested = Value::native("nested", move |vm, _| {
        match vm.call_pausable(draw.clone(), Vec::new())? {
            Pausable::Finished(values) => Ok(values),
            Pausable::Paused(_) => Err(astral_pluto_vm::Error::message("paused")),
        }
    });
    vm.set_global("nested", nested);

    let results = vm.run(b"return nested() + nested()", "=outer");
    assert_eq!(numbers(&results.ok().expect("runs")), [Some(2)]);
}
