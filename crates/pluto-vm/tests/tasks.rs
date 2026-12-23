use std::cell::Cell;
use std::rc::Rc;

use astral_pluto_vm::{HookEvent, HookMask, Kind, Value, Vm};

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
