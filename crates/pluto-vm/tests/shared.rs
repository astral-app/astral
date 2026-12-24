use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

use astral_pluto_vm::{Kind, SharedCode, Value, Vm};

const LIBRARY: &str = r##"
local Point = {}
Point.__index = Point

function Point.new(x) return setmetatable({ x = x, history = {} }, Point) end

function Point:move(by)
    self.history[#self.history + 1] = self.x
    self.x += by
    return self
end

local wide = 0x7123456789abcdef
local long = "a constant that is too long to be interned by any of the virtual machines"

function walk(steps)
    local point = Point.new(0)
    for step = 1, steps do point:move(step) end
    return point.x + #point.history, wide, long
end

function adders(count)
    local made = {}
    for index = 1, count do made[index] = function(value) return value + index end end
    local total = 0
    for _, add in ipairs(made) do total = add(total) end
    return total
end

function broken() return nothing.here end

visits = (visits or 0) + 1
"##;

fn library() -> &'static SharedCode {
    static LIBRARY_CODE: OnceLock<SharedCode> = OnceLock::new();

    LIBRARY_CODE.get_or_init(|| {
        let bytecode = astral_pluto::compile(LIBRARY.as_bytes(), "=library").expect("compiles");
        SharedCode::load(&bytecode).expect("loads")
    })
}

fn started() -> Vm {
    let mut vm = Vm::sharing(library());
    let main = vm.load_shared(library());
    assert!(vm.call(main, Vec::new()).is_ok());
    vm
}

fn printed(vm: &mut Vm, source: &str) -> String {
    let output = Rc::new(RefCell::new(Vec::new()));
    let sink = output.clone();
    vm.output = Box::new(move |bytes| sink.borrow_mut().extend_from_slice(bytes));
    assert!(vm.run(source.as_bytes(), "=plugin").is_ok());
    let bytes = output.borrow().clone();
    String::from_utf8(bytes).expect("text")
}

#[test]
fn every_vm_keeps_its_own_globals() {
    let mut first = started();
    let mut second = started();

    assert_eq!(printed(&mut first, "visits += 5 print(visits)"), "6\n");
    assert_eq!(printed(&mut second, "print(visits)"), "1\n");
}

#[test]
fn shared_code_outlives_its_vms_and_is_not_counted_against_them() {
    drop(started());
    let mut vm = Vm::sharing(library());
    vm.collect_garbage();
    let before = vm.memory();
    let main = vm.load_shared(library());
    vm.collect_garbage();

    assert!(vm.memory() - before < 512);
    assert!(vm.call(main, Vec::new()).is_ok());
    assert_eq!(
        printed(&mut vm, "print(walk(1000))"),
        "501500\t8152436061464415727\ta constant that is too long to be interned by any of the virtual machines\n"
    );
}

#[test]
fn code_loaded_later_uses_the_shared_strings() {
    let text = |vm: &mut Vm| {
        let Ok(values) = vm.run(b"return 'history'", "=plugin") else {
            panic!("the chunk does not run");
        };

        match values.first().map(Value::kind) {
            Some(Kind::Str(text)) => astral_pluto_vm::Str::as_ptr(&text) as usize,
            _ => panic!("no text"),
        }
    };

    assert_eq!(text(&mut started()), text(&mut started()));
}

#[test]
fn errors_name_the_shared_function_and_its_line() {
    assert_eq!(
        printed(&mut started(), "print(pcall(broken))"),
        "false\tlibrary:30: attempt to index a nil value (global 'nothing')\n"
    );
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn vms_on_many_threads_run_the_same_code_at_once() {
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..25 {
                    let mut vm = started();
                    assert_eq!(
                        printed(&mut vm, "print(adders(300), (walk(300)))"),
                        "45150\t45450\n"
                    );
                }
            });
        }
    });
}
