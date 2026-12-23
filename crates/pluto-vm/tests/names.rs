use std::cell::RefCell;
use std::rc::Rc;

use astral_pluto_vm::{HookEvent, HookMask, Value, Vm, display};

#[test]
fn a_function_is_named_after_how_it_was_called() {
    let mut vm = Vm::new();
    let library = vm.debug_library();
    vm.set_global("debug", Value::Table(library));
    let source = r#"local found = {}
        local function note()
            local info = debug.getinfo(2, "n")
            found[#found + 1] = `{info.namewhat}:{tostring(info.name)}`
            return 1
        end
        local function plain() note() return 1 end
        local holder = { field = function() note() return 1 end }
        function holder:method() note() return 1 end
        function everywhere() note() return 1 end
        local total = plain() + holder.field() + holder:method() + everywhere()
        pcall(function() note() return 1 end)
        return table.concat(found, " ")"#
        .replace(
            "`{info.namewhat}:{tostring(info.name)}`",
            "info.namewhat .. ':' .. tostring(info.name)",
        );
    let found = vm.run(source.as_bytes(), "=names").ok().expect("runs");
    assert_eq!(
        display(&found[0]),
        "local:plain field:field method:method global:everywhere :nil"
    );
}

#[test]
fn a_line_hook_sees_the_line_that_runs_next() {
    let mut vm = Vm::new();
    let lines = Rc::new(RefCell::new(Vec::new()));
    let seen = lines.clone();
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, event| {
            if let (HookEvent::Line(line), Some(info)) = (event, vm.frame_info(0)) {
                seen.borrow_mut().push((line, info.current_line));
            }
            Ok(())
        })),
        HookMask {
            count: 0,
            lines: true,
        },
    );
    assert!(
        vm.run(b"local a = 1\nlocal b = a\nreturn b", "=lines")
            .is_ok()
    );
    let lines = lines.borrow();
    assert!(
        lines.contains(&(2, 2)) && lines.contains(&(3, 3)),
        "{lines:?}"
    );
    assert!(
        lines.iter().all(|(line, current)| line == current),
        "{lines:?}"
    );
}

#[test]
fn a_line_hook_runs_once_for_a_line_that_calls_functions() {
    let mut vm = Vm::new();
    let lines = Rc::new(RefCell::new(Vec::new()));
    let seen = lines.clone();
    vm.set_hook(
        Some(Rc::new(move |_: &mut Vm, event| {
            if let HookEvent::Line(line) = event {
                seen.borrow_mut().push(line);
            }
            Ok(())
        })),
        HookMask {
            count: 0,
            lines: true,
        },
    );
    let source = b"local function id(value)\n\treturn value\nend\nlocal a = 1\nlocal b = id(id(a) + id(a)) + 1\nreturn b";
    assert!(vm.run(source, "=lines").is_ok());
    let lines = lines.borrow();
    let runs = |line: i32| lines.iter().filter(|seen| **seen == line).count();
    assert_eq!((runs(2), runs(5), runs(6)), (3, 1, 1), "{lines:?}");
}
