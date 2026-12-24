use std::time::{Duration, Instant};

const ROUNDS: usize = 3;

const WORKLOADS: [(&str, &str); 8] = [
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
        "pairs",
        "local items = {}\nfor i = 1, 100000 do items[i] = i end\nlocal total = 0\nfor round = 1, 20 do for _, item in pairs(items) do total = total + item end end\nreturn total",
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

fn run(source: &str) -> Duration {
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
    for (name, source) in WORKLOADS {
        let elapsed = best(|| run(source));
        println!("{name:<12} {:>8.1}ms", elapsed.as_secs_f64() * 1000.0);
    }
}
