use std::ffi::{CString, c_int};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use astral_lua::api as lua;
use astral_pluto_vm::HookMask;

const ROUNDS: usize = 3;

const WORKLOADS: [(&str, &str); 12] = [
    (
        "fill",
        "local items = {}\nfor i = 1, 6000000 do items[i] = i * 2 end\nreturn #items",
    ),
    (
        "read",
        "local items = table.create and {} or {}\nfor i = 1, 1000000 do items[i] = i end\nlocal total = 0\nfor round = 1, 30 do for i = 1, #items do total = total + items[i] end end\nreturn total",
    ),
    (
        "callsonly",
        "local function f(a) return a end\nlocal t = 0\nfor i = 1, 10000000 do t = t + f(i) end\nreturn t",
    ),
    (
        "calls",
        "local function fib(n) if n < 2 then return n end return fib(n - 1) + fib(n - 2) end\nreturn fib(30)",
    ),
    (
        "arithmetic",
        "local total = 0\nfor i = 1, 20000000 do total = total + i % 7 * 3 end\nreturn total",
    ),
    (
        "fields",
        "local point = { x = 1, y = 2, z = 3 }\nlocal total = 0\nfor i = 1, 5000000 do\n  point.x = point.y + i\n  point.y = point.z - point.x\n  total = total + point.x\nend\nreturn total",
    ),
    (
        "methods",
        "local Counter = {}\nCounter.__index = Counter\nfunction Counter.new() return setmetatable({ count = 0 }, Counter) end\nfunction Counter:add(n) self.count = self.count + n return self end\nlocal counter = Counter.new()\nfor i = 1, 5000000 do counter:add(i) end\nreturn counter.count",
    ),
    (
        "arrays",
        "local items = {}\nfor i = 1, 3000000 do items[i] = i * 2 end\nlocal total = 0\nfor round = 1, 3 do for i = 1, #items do total = total + items[i] end end\nreturn total",
    ),
    (
        "strings",
        "local parts = {}\nfor i = 1, 300000 do parts[#parts + 1] = tostring(i) .. ':' .. string.rep('x', i % 5) end\nlocal joined = table.concat(parts, ',')\nlocal count = 0\nfor word in joined:gmatch('[^,]+') do count = count + #word end\nreturn count",
    ),
    (
        "natives",
        "local count = 0\nfor i = 1, 5000000 do if type(i) == 'number' and rawlen('ab') == 2 then count = count + 1 end end\nreturn count",
    ),
    (
        "closures",
        "local function each(items, visit) for i = 1, #items do visit(items[i], i) end end\nlocal items = { 'a', 'b', 'c', 'd' }\nlocal seen = 0\nfor round = 1, 800000 do each(items, function(item, index) if item ~= 'c' then seen = seen + index end end) end\nreturn seen",
    ),
    (
        "allocation",
        "local kept\nfor i = 1, 2000000 do kept = { id = i, name = 'n', tags = { i } } end\nreturn kept.id",
    ),
];

const SLICE_INSTRUCTIONS: c_int = 5000;

#[derive(Clone, Copy, PartialEq)]
enum Budget {
    Off,
    On,
}

unsafe extern "C" fn spend(_state: *mut lua::LuaState, _debug: *mut lua::LuaDebug) {
    static SPENT: AtomicU64 = AtomicU64::new(0);
    SPENT.fetch_add(1, Ordering::Relaxed);
}

fn run_c(source: &str, budget: Budget) -> Duration {
    let source = CString::new(source).expect("source without NUL");

    unsafe {
        let state = lua::luaL_newstate();

        for (name, open) in [
            (c"_G", lua::luaopen_base as lua::CFunction),
            (c"table", lua::luaopen_table),
            (c"string", lua::luaopen_string),
        ] {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::pop(state, 1);
        }

        if budget == Budget::On {
            lua::lua_sethook(state, Some(spend), lua::MASKCOUNT, SLICE_INSTRUCTIONS);
        }

        let started = Instant::now();
        let loaded = lua::luaL_loadbufferx(
            state,
            source.as_ptr(),
            source.as_bytes().len(),
            c"=bench".as_ptr(),
            c"t".as_ptr(),
        );
        assert_eq!(loaded, lua::OK, "C Pluto failed to load");
        assert_eq!(lua::pcall(state, 0, 1), lua::OK, "C Pluto failed to run");
        let elapsed = started.elapsed();
        lua::lua_close(state);
        elapsed
    }
}

fn run_rust(source: &str, budget: Budget, jit: bool) -> Duration {
    let mut vm = astral_pluto_vm::Vm::new();
    vm.set_jit(jit);

    if budget == Budget::On {
        let mask = HookMask {
            count: SLICE_INSTRUCTIONS as u32,
            lines: false,
        };
        vm.set_hook(Some(Rc::new(|_, _| Ok(()))), mask);
    }

    let started = Instant::now();
    let results = vm.run(source.as_bytes(), "=bench");
    assert!(results.is_ok(), "pluto-vm failed to run");
    started.elapsed()
}

fn best(mut run: impl FnMut() -> Duration) -> Duration {
    (0..ROUNDS).map(|_| run()).min().unwrap_or_default()
}

fn main() {
    let mut products = [1.0f64; 4];

    println!(
        "{:<12} {:>10} {:>10} {:>14} {:>16} {:>14}",
        "workload", "c", "c budget", "rust, no jit", "rust, budget", "rust, jit"
    );

    for (name, source) in WORKLOADS {
        let native = best(|| run_c(source, Budget::Off)).as_secs_f64();
        let budgeted = best(|| run_c(source, Budget::On)).as_secs_f64();
        let columns = [
            native,
            best(|| run_rust(source, Budget::Off, false)).as_secs_f64(),
            best(|| run_rust(source, Budget::On, false)).as_secs_f64(),
            best(|| run_rust(source, Budget::Off, true)).as_secs_f64(),
        ];

        for (product, seconds) in products.iter_mut().zip(columns) {
            *product *= seconds / budgeted;
        }

        let [native, plain, limited, jit] = columns;
        println!(
            "{name:<12} {:>8.1}ms {:>8.1}ms {:>7.1}ms {:>4.2}x {:>8.1}ms {:>5.2}x {:>7.1}ms {:>4.2}x",
            native * 1000.0,
            budgeted * 1000.0,
            plain * 1000.0,
            plain / budgeted,
            limited * 1000.0,
            limited / budgeted,
            jit * 1000.0,
            jit / budgeted,
        );
    }

    let [native, plain, limited, jit] =
        products.map(|product| product.powf(1.0 / WORKLOADS.len() as f64));
    println!(
        "against C with the sandbox's budget: C {native:.2}x, Rust without JIT {plain:.2}x, Rust with a limit {limited:.2}x, Rust with JIT {jit:.2}x"
    );
}
