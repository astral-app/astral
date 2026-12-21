use std::ffi::CString;
use std::time::{Duration, Instant};

use astral_lua::api as lua;

const ROUNDS: usize = 3;

const WORKLOADS: [(&str, &str); 10] = [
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
        "allocation",
        "local kept\nfor i = 1, 2000000 do kept = { id = i, name = 'n', tags = { i } } end\nreturn kept.id",
    ),
];

fn run_c(source: &str) -> Duration {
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

fn run_rust(source: &str) -> Duration {
    let mut vm = astral_pluto_vm::Vm::new();
    let started = Instant::now();
    let results = vm.run(source.as_bytes(), "=bench");
    assert!(results.is_ok(), "pluto-vm failed to run");
    started.elapsed()
}

fn best(mut run: impl FnMut() -> Duration) -> Duration {
    (0..ROUNDS).map(|_| run()).min().unwrap_or_default()
}

fn main() {
    let mut product = 1.0f64;

    println!(
        "{:<12} {:>10} {:>10} {:>7}",
        "workload", "c", "rust", "ratio"
    );

    for (name, source) in WORKLOADS {
        let native = best(|| run_c(source));
        let rust = best(|| run_rust(source));
        let ratio = rust.as_secs_f64() / native.as_secs_f64();
        product *= ratio;
        println!(
            "{name:<12} {:>8.1}ms {:>8.1}ms {ratio:>6.2}x",
            native.as_secs_f64() * 1000.0,
            rust.as_secs_f64() * 1000.0
        );
    }

    let geometric = product.powf(1.0 / WORKLOADS.len() as f64);
    println!("geometric mean ratio {geometric:.2}x");
}
