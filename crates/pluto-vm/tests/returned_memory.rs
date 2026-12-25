use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use astral_pluto_vm::{Kind, Value, Vm, display};

const SLACK: isize = 4096;

struct Counting;

thread_local! {
    static HELD: Cell<isize> = const { Cell::new(0) };
}

fn change(bytes: isize) {
    let _ = HELD.try_with(|held| held.set(held.get() + bytes));
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        change(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        change(-(layout.size() as isize));
        unsafe { System.dealloc(pointer, layout) };
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        change(size as isize - layout.size() as isize);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn run(vm: &mut Vm, source: &str) -> Vec<Value> {
    match vm.run(source.as_bytes(), "=memory") {
        Ok(values) => values,
        Err(error) => panic!("{}", display(&error.value())),
    }
}

fn held_after(vm: &mut Vm, source: &str) -> isize {
    drop(run(vm, source));
    vm.collect_garbage();
    vm.collect_garbage();
    HELD.get()
}

fn returns_to_its_start(work: &str) {
    let mut vm = Vm::new();
    let many = format!("for i = 1, 20000 do {work} end");
    let first = held_after(&mut vm, &many);
    let second = held_after(&mut vm, &many);
    let kept = second - first;

    assert!(kept <= SLACK, "{kept} bytes stay after more of: {work}");
    let start = held_after(&mut Vm::new(), "");
    let grown = first - start;
    assert!(grown <= 16 * SLACK, "{grown} bytes stay after: {work}");
}

#[test]
fn finished_tasks_give_their_memory_back() {
    returns_to_its_start("coroutine.resume(coroutine.create(function() return i end))");
    returns_to_its_start(
        "local task = coroutine.create(function() coroutine.yield({ i }) end)
        coroutine.resume(task) coroutine.resume(task)",
    );
    returns_to_its_start("coroutine.resume(coroutine.create(function() error('no') end))");
    returns_to_its_start("coroutine.create(function() end)");
}

#[test]
fn tasks_that_lead_back_to_themselves_give_their_memory_back() {
    returns_to_its_start(
        "local step
        step = coroutine.wrap(function() coroutine.yield(step) end)
        step()",
    );
    returns_to_its_start(
        "local task
        task = coroutine.create(function() coroutine.yield(task) end)
        coroutine.resume(task)",
    );
    returns_to_its_start(
        "local held = {}
        held.step = coroutine.wrap(function() return held end)",
    );
}

#[test]
fn a_finished_task_that_is_kept_holds_nothing_it_worked_with() {
    let mut vm = Vm::new();
    let start = held_after(&mut vm, "kept = {}");
    let end = held_after(
        &mut vm,
        "for i = 1, 200 do
            local task = coroutine.create(function()
                local text = string.rep('x', 100000 + i)
                if i % 2 == 0 then error({ i }) end
                return #text
            end)
            coroutine.resume(task)
            kept[i] = task
        end",
    );
    let each = (end - start) / 200;

    assert!(each < 1024, "{each} bytes for each");
}

fn keeps_nothing(source: &str) {
    let work = || {
        let mut vm = Vm::new();
        vm.output = Box::new(|_| ());
        let _ = vm.run(source.as_bytes(), "=memory");
    };

    work();
    let before = HELD.get();
    work();
    work();
    assert_eq!(HELD.get() - before, 0, "after: {source}");
}

#[test]
fn a_dropped_vm_gives_its_memory_back() {
    keeps_nothing("");
    keeps_nothing("local list = { 1, 2 } return list:concat(',')");
    keeps_nothing("local a, b = {}, {} a.b, b.a = b, a kept = a");
    keeps_nothing("text = 'a' text.b = 1");
    keeps_nothing(
        "kept = {} kept.step = coroutine.wrap(function() coroutine.yield(kept) end) kept.step()",
    );
    keeps_nothing("kept = coroutine.create(function() kept() end) coroutine.resume(kept)");
    keeps_nothing("setmetatable(_G, { __gc = function(self) again = { self } end })");
}

#[test]
fn a_vm_closes_once() {
    let mut vm = Vm::new();
    let calls = run(
        &mut vm,
        "local calls = {}
        kept = setmetatable({}, { __gc = function() calls[#calls + 1] = true end })
        return calls",
    );

    let Some(Kind::Table(calls)) = calls.first().map(Value::kind) else {
        panic!("no table");
    };

    vm.close();
    assert_eq!(calls.borrow().length(), 1);
    vm.close();
    drop(vm);
    assert_eq!(calls.borrow().length(), 1);
}

#[cfg(panic = "unwind")]
#[test]
fn unwinding_runs_no_finalizer() {
    let ran = std::rc::Rc::new(Cell::new(false));
    let seen = ran.clone();

    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let mut vm = Vm::new();
        vm.set_global(
            "ran",
            Value::native("ran", move |_, _| {
                seen.set(true);
                Ok(Vec::new())
            }),
        );
        run(
            &mut vm,
            "local ran = ran kept = setmetatable({}, { __gc = function() ran() end })",
        );
        panic!("on purpose");
    }));

    assert!(unwound.is_err());
    assert!(!ran.get());
}
