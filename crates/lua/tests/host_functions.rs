use std::cell::RefCell;
use std::rc::Rc;

use astral_lua::api::{
    ALL_RESULTS, Flow, HookEvent, HookMask, Mode, Outcome, REGISTRYINDEX, Type, upvalue_index,
};

use astral_lua::handle::{CallFrame, Lua, OwnedLua};
use astral_lua::libraries;

fn with_libraries() -> OwnedLua {
    let mut lua = OwnedLua::new();
    lua.open_libraries(&libraries::STANDARD);

    lua
}

fn run(lua: &mut Lua, source: &str, results: i32) -> Result<(), String> {
    if lua.load(source.as_bytes(), "=chunk", Mode::Text) && lua.pcall(0, results) {
        Ok(())
    } else {
        Err(lua.text(-1).unwrap_or_default())
    }
}

fn add_to_upvalue(lua: &mut Lua) -> Outcome {
    let sum = lua.check_integer(1)? + lua.to_integer(upvalue_index(1));
    lua.push_integer(sum);
    lua.push_value(upvalue_index(2));

    Ok(2)
}

#[test]
fn closures_keep_their_upvalues() {
    let mut lua = with_libraries();
    lua.push_integer(40);
    lua.push_str("kept");
    lua.push_closure(add_to_upvalue, 2);
    lua.set_global("add");
    run(&mut lua, "return add(2)", ALL_RESULTS).unwrap();
    assert_eq!((lua.top(), lua.to_integer(1)), (2, 42));
    assert_eq!(lua.text(2).as_deref(), Some("kept"));
}

#[test]
fn errors_from_host_functions_reach_pcall() {
    let mut lua = with_libraries();
    lua.push_function(add_to_upvalue);
    lua.set_global("add");
    run(&mut lua, "return pcall(add, {})", 2).unwrap();
    assert!(!lua.to_bool(1));
    assert_eq!(
        lua.text(2).as_deref(),
        Some("bad argument #1 (number expected, got table)")
    );
    assert!(run(&mut lua, "add()", 0).unwrap_err().contains("no value"));
}

fn read_name(lua: &mut Lua) -> Outcome {
    lua.get_field(1, "name");

    Ok(1)
}

#[test]
fn a_metamethod_error_fails_the_host_function_that_met_it() {
    let mut lua = with_libraries();
    lua.push_function(read_name);
    lua.set_global("read_name");
    let source =
        "local broken = setmetatable({}, { __index = function() error('no names', 0) end })
        local ok, message = pcall(read_name, broken)
        return ok, message, read_name({ name = 'fine' })";
    run(&mut lua, source, 3).unwrap();
    assert!(!lua.to_bool(1));
    assert_eq!(lua.text(2).as_deref(), Some("no names"));
    assert_eq!(lua.text(3).as_deref(), Some("fine"));
}

fn call_twice(lua: &mut Lua) -> Outcome {
    lua.push_value(1);
    let failed = !lua.pcall(0, 0);
    lua.push_bool(failed);
    lua.push_value(2);
    lua.pcall(0, 1);

    Ok(2)
}

#[test]
fn a_failed_nested_call_does_not_fail_its_caller() {
    let mut lua = with_libraries();
    lua.push_function(call_twice);
    lua.set_global("call_twice");
    let source = "return call_twice(function() error('first') end, function() return 'second' end)";
    run(&mut lua, source, 2).unwrap();
    assert!(lua.to_bool(1));
    assert_eq!(lua.text(2).as_deref(), Some("second"));
}

struct Noisy(Rc<RefCell<u32>>);

impl Drop for Noisy {
    fn drop(&mut self) {
        *self.0.borrow_mut() += 1;
    }
}

#[test]
fn objects_are_read_by_type_and_dropped_once() {
    let drops = Rc::new(RefCell::new(0));
    let mut lua = OwnedLua::new();
    lua.push_object(Noisy(drops.clone()));
    assert_eq!(lua.kind(1), Type::Userdata);
    assert!(lua.object::<Noisy>(1).is_some());
    assert!(lua.object::<String>(1).is_none());
    lua.push_value(1);
    lua.pop(1);
    assert_eq!(*drops.borrow(), 0);
    lua.pop(1);
    assert_eq!(*drops.borrow(), 1);
    lua.push_object(Noisy(drops.clone()));
    drop(lua);
    assert_eq!(*drops.borrow(), 2);
}

#[test]
fn references_survive_and_are_used_again() {
    let mut lua = OwnedLua::new();
    lua.push_str("first");
    let first = lua.reference();
    lua.push_str("second");
    let second = lua.reference();
    assert_ne!(first, second);
    lua.push_reference(first);
    assert_eq!(lua.text(-1).as_deref(), Some("first"));
    lua.release(first);
    lua.push_reference(first);
    assert!(lua.is_none_or_nil(-1));
    lua.push_str("third");
    assert_eq!(lua.reference(), first);
}

#[test]
fn metatables_are_made_once_by_name() {
    let mut lua = OwnedLua::new();
    assert!(lua.new_metatable("astral:test"));
    assert!(!lua.new_metatable("astral:test"));
    assert!(lua.raw_equal(1, 2));
    lua.get_field(REGISTRYINDEX, "astral:test");
    assert!(lua.raw_equal(1, 3));
    lua.get_field(1, "__name");
    assert_eq!(lua.text(-1).as_deref(), Some("astral:test"));
}

#[test]
fn stack_operations_move_values() {
    let mut lua = OwnedLua::new();

    for value in 1..=4 {
        lua.push_integer(value);
    }

    lua.insert(2);
    lua.remove(1);
    let values: Vec<i64> = (1..=lua.top()).map(|index| lua.to_integer(index)).collect();
    assert_eq!(values, [4, 2, 3]);
    assert_eq!((lua.absolute(-1), lua.kind(9)), (3, Type::None));
    lua.set_top(1);
    lua.set_top(2);
    assert_eq!((lua.to_integer(1), lua.kind(2)), (4, Type::Nil));
    lua.pop(9);
    assert_eq!(lua.top(), 0);
}

#[test]
fn a_count_hook_stops_a_loop() {
    let mut lua = with_libraries();
    let hook = lua.hook(|_, _| Err("stopped".to_owned()));
    lua.set_hook(
        &hook,
        HookMask {
            count: 100,
            lines: false,
        },
    );
    assert_eq!(
        run(&mut lua, "while true do end", 0).unwrap_err(),
        "stopped"
    );
    lua.clear_hook();
    assert_eq!(run(&mut lua, "for _ = 1, 1000 do end", 0), Ok(()));
}

#[test]
fn a_line_hook_sees_every_line_and_its_locals() {
    let mut lua = with_libraries();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let lines = seen.clone();
    let hook = lua.hook(move |lua, event| {
        let HookEvent::Line(line) = event else {
            return Ok(Flow::Continue);
        };

        let frame = lua.frame(0).ok_or("no frame")?;
        let info = lua.frame_info(frame).ok_or("no info")?;
        assert_eq!(
            (&info.source[..], info.current_line),
            (&b"=chunk"[..], line)
        );
        let local = lua.get_local(frame, 1);
        lines
            .borrow_mut()
            .push((line, local.map(|name| (name, lua.to_integer(-1)))));

        Ok(Flow::Continue)
    });
    lua.set_hook(
        &hook,
        HookMask {
            count: 0,
            lines: true,
        },
    );
    run(&mut lua, "local x = 1\nx = x + 1\nreturn x", 1).unwrap();
    assert_eq!(
        *seen.borrow(),
        [
            (1, None),
            (2, Some(("x".to_owned(), 1))),
            (3, Some(("x".to_owned(), 2)))
        ]
    );
}

fn caller_line(lua: &mut Lua) -> Outcome {
    assert_eq!(lua.frame(0), Some(CallFrame::Host));
    let caller = lua.frame(1).ok_or("no caller")?;
    let info = lua.frame_info(caller).ok_or("no info")?;
    lua.push_integer(info.current_line.into());

    Ok(1)
}

#[test]
fn a_host_function_finds_its_caller() {
    let mut lua = with_libraries();
    lua.push_function(caller_line);
    lua.set_global("caller_line");
    run(&mut lua, "\n\nlocal line = caller_line()\nreturn line", 1).unwrap();
    assert_eq!(lua.to_integer(-1), 3);
}

#[test]
fn a_chunk_must_match_the_mode_it_is_loaded_in() {
    let mut lua = OwnedLua::new();
    assert!(lua.load(b"return 7", "=chunk", Mode::Text));
    let bytecode = lua.dump(true).unwrap();
    assert!(lua.load(&bytecode, "=chunk", Mode::Bytecode) && lua.pcall(0, 1));
    assert_eq!(lua.to_integer(-1), 7);
    assert!(!lua.load(&bytecode, "=chunk", Mode::Text));
    assert_eq!(
        lua.text(-1).as_deref(),
        Some("attempt to load a binary chunk (mode is 't')")
    );
    assert!(!lua.load(b"return 7", "=chunk", Mode::Bytecode));
    assert_eq!(
        lua.text(-1).as_deref(),
        Some("attempt to load a text chunk (mode is 'b')")
    );
}
