use std::cell::Cell;
use std::rc::Rc;

use astral_pluto_vm::{Error, HookMask, Kind, Trace, Value, Vm, display};

const LIMIT: usize = 4 << 20;

fn failed(vm: &mut Vm, source: &str) -> (Value, Option<Trace>) {
    let error = vm
        .run(source.as_bytes(), "=plugin")
        .err()
        .expect("an error")
        .value();
    let trace = vm.take_trace(&error);

    (error, trace)
}

fn traced(source: &str) -> Trace {
    failed(&mut Vm::new(), source).1.expect("a trace")
}

fn places(trace: &Trace) -> Vec<(i32, Option<String>)> {
    trace
        .frames
        .iter()
        .map(|frame| {
            let name = frame.name.as_ref();
            (
                frame.line,
                name.map(|name| String::from_utf8_lossy(name).into_owned()),
            )
        })
        .collect()
}

fn named(line: i32, name: &str) -> (i32, Option<String>) {
    (line, Some(name.to_owned()))
}

fn locals(trace: &Trace, level: usize) -> Vec<String> {
    trace.frames[level]
        .locals
        .iter()
        .map(|local| format!("{} {}", String::from_utf8_lossy(&local.name), local.kind))
        .collect()
}

#[test]
fn names_the_running_functions_and_the_types_of_their_locals() {
    let trace = traced(
        "local function show(user, count)
            local title = 'secret'
            return user.name.first .. title
        end
        local app = {}
        function app.open(id)
            local shown = show({ id = id }, 2)
            return shown
        end
        local done = app.open('1234')",
    );

    assert_eq!(
        places(&trace),
        [named(3, "show"), named(7, "open"), (10, None)]
    );
    assert_eq!(
        locals(&trace, 0),
        ["user table", "count number", "title string"]
    );
    assert_eq!(locals(&trace, 1), ["id string"]);
    assert_eq!(locals(&trace, 2), ["show function", "app table"]);
    assert!(!format!("{trace:?}").contains("secret"));
    assert!(!format!("{trace:?}").contains("1234"));
}

#[test]
fn keeps_the_place_where_a_passed_on_error_was_raised() {
    let through_a_task = traced(
        "local function fail() local x = nil; x.y = 1 end
        local task = coroutine.create(function() fail() end)
        local ok, problem = coroutine.resume(task)
        error(problem, 0)",
    );
    assert_eq!(
        places(&through_a_task),
        [named(1, "fail"), (2, None), (3, None)]
    );

    let through_a_native = traced(
        "table.sort({ 3, 2, 1 }, function(left, right)
            return left.size < right.size
        end)",
    );
    assert_eq!(places(&through_a_native), [(2, None), (1, None)]);
}

#[test]
fn forgets_errors_the_program_caught() {
    let mut vm = Vm::new();
    let (_, trace) = failed(
        &mut vm,
        "pcall(function() error('first') end)
        pcall(table.sort, { 2, 1 }, function() error('second') end)
        error('third')",
    );
    assert_eq!(places(&trace.expect("a trace")), [(3, None)]);

    vm.run(
        b"coroutine.resume(coroutine.create(function() error('caught') end))",
        "=plugin",
    )
    .ok()
    .expect("no error");
    assert!(vm.take_trace(&Value::str("caught")).is_none());
}

#[test]
fn shortens_long_chains() {
    let trace = traced(
        "local function down(n) if n == 0 then error('deep') end down(n - 1) return n end down(50)",
    );
    assert_eq!(trace.frames.len(), 12);
    assert_eq!(trace.left_out, 52 - 12);
}

#[test]
fn a_memory_error_names_the_largest_tables_but_no_unwritten_keys() {
    for jit in [true, false] {
        let mut vm = Vm::new();
        vm.set_jit(jit);
        vm.set_memory_limit(LIMIT);
        let (error, trace) = failed(
            &mut vm,
            "local cache = { users = {}, small = { 1, 2 } }
            local function add(index)
                cache.users['person' .. index] = { id = index }
            end
            local function fill()
                for index = 1, 1e9 do add(index) end
            end
            fill()",
        );
        assert_eq!(display(&error), "not enough memory");
        let trace = trace.expect("a trace");
        assert_eq!(trace.frames[0].line, 3, "{trace:?}");
        assert_eq!(trace.frames.last().map(|frame| frame.line), Some(8));
        let names: Vec<&str> = trace
            .largest_tables
            .iter()
            .map(|table| table.name.as_str())
            .collect();
        assert_eq!(names.len(), 5);
        assert!(names[..2].contains(&"cache.users"), "{names:?}");
        assert!(names[..2].contains(&"cache.users[*]"), "{names:?}");
        assert!(trace.largest_tables[0].bytes > LIMIT / 8, "{trace:?}");
        assert!(!format!("{trace:?}").contains("person"));
    }
}

#[test]
fn says_which_line_is_running_when_the_budget_is_counted() {
    let mut vm = Vm::new();
    let line = Rc::new(Cell::new(0));
    let seen = line.clone();
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, _| {
            seen.set(vm.running_place().map_or(-1, |(_, line)| line));
            Err(Error::message("budget"))
        })),
        HookMask {
            count: 100_000,
            lines: false,
        },
    );
    let (_, trace) = failed(
        &mut vm,
        "local total = 0

        while true do
            total += 1
        end",
    );
    assert!((3..=5).contains(&line.get()), "{}", line.get());
    assert!((3..=5).contains(&trace.expect("a trace").frames[0].line));
}

#[test]
fn a_table_error_keeps_its_trace_without_the_table() {
    let mut vm = Vm::new();
    let (error, trace) = failed(
        &mut vm,
        "local function fail() error({ code = 1 }) end fail()",
    );
    assert!(matches!(error.kind(), Kind::Table(_)));
    assert_eq!(places(&trace.expect("a trace"))[0], named(1, "fail"));
}
