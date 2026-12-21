use std::cell::RefCell;
use std::rc::Rc;

#[cfg(target_os = "android")]
fn untag_heap_for_nan_boxing() {
    const SET_HEAP_TAGGING_LEVEL: i32 = -204;
    const HEAP_TAGGING_NONE: i32 = 0;
    unsafe extern "C" {
        fn mallopt(parameter: i32, value: i32) -> i32;
    }
    unsafe { mallopt(SET_HEAP_TAGGING_LEVEL, HEAP_TAGGING_NONE) };
}

#[cfg(not(target_os = "android"))]
fn untag_heap_for_nan_boxing() {}

fn run(source: &str, jit: bool) -> String {
    untag_heap_for_nan_boxing();
    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = printed.clone();
    let mut vm = astral_pluto_vm::Vm::new();
    vm.set_jit(jit);
    vm.output = Box::new(move |bytes| sink.borrow_mut().extend_from_slice(bytes));
    if let Err(error) = vm.run(source.as_bytes(), "=jit") {
        let message = match error.value().kind() {
            astral_pluto_vm::Kind::Str(text) => String::from_utf8_lossy(&text).into_owned(),
            other => other.type_name().to_owned(),
        };
        printed
            .borrow_mut()
            .extend_from_slice(format!("error: {message}\n").as_bytes());
    }
    let bytes = printed.borrow().clone();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn agrees(source: &str, expected: &str) {
    assert_eq!(run(source, false), expected, "interpreter");
    assert_eq!(run(source, true), expected, "jit");
}

#[test]
fn sums_and_mods_integers() {
    agrees(
        "local total = 0\nfor i = 1, 1000 do total = total + i % 7 * 3 - 1 end\nprint(total)",
        "8009\n",
    );
}

#[test]
fn fills_and_reads_growing_arrays() {
    agrees(
        "local items = {}\nfor i = 1, 5000 do items[i] = i * 2 end\nlocal total = 0\nfor i = 1, #items do total = total + items[i] end\nprint(#items, total)",
        "5000\t25005000\n",
    );
}

#[test]
fn leaves_the_inline_integer_range_mid_loop() {
    agrees(
        "local x = (1 << 47) - 40\nfor i = 1, 100 do x = x + 1 end\nprint(x, math.type(x))",
        "140737488355388\tinteger\n",
    );
}

#[test]
fn switches_to_floats_mid_loop() {
    agrees(
        "local x = 0\nfor i = 1, 100 do if i == 50 then x = x + 0.5 else x = x + i end end\nprint(x)",
        "5000.5\n",
    );
}

#[test]
fn keeps_newindex_metamethods() {
    agrees(
        "local seen = 0\nlocal t = setmetatable({}, { __newindex = function(t, k, v) seen = seen + 1; rawset(t, k, v) end })\nfor i = 1, 100 do t[i] = i end\nprint(seen, #t)",
        "100\t100\n",
    );
}

#[test]
fn keeps_index_metamethods_for_holes() {
    agrees(
        "local t = setmetatable({}, { __index = function(_, k) return k * 10 end })\nfor i = 1, 50, 2 do t[i] = i end\nlocal total = 0\nfor i = 1, 50 do total = total + t[i] end\nprint(total)",
        "7125\n",
    );
}

#[test]
fn reads_strings_and_nils_through_the_slow_path() {
    agrees(
        "local t = {}\nfor i = 1, 64 do t[i] = tostring(i) end\nlocal last\nfor i = 1, 70 do last = t[i] end\nprint(last, t[64])",
        "nil\t64\n",
    );
}

#[test]
fn branches_on_comparisons_and_truthiness() {
    agrees(
        "local small, big, flags = 0, 0, 0\nlocal flag = false\nfor i = 1, 200 do\n  if i < 50 then small = small + 1 elseif i >= 150 then big = big + 1 end\n  if i == 100 then flag = true end\n  if flag then flags = flags + 1 end\n  if i <= 10 then small = small + 0 end\nend\nprint(small, big, flags)",
        "49\t51\t101\n",
    );
}

#[test]
fn compares_registers() {
    agrees(
        "local a, b, hits = 0, 100, 0\nfor i = 1, 200 do\n  a = a + 1\n  if a < b then hits = hits + 1 end\n  if a == b then hits = hits + 1000 end\n  if a <= b then hits = hits + 1 end\nend\nprint(hits)",
        "1199\n",
    );
}

#[test]
fn breaks_out_of_compiled_loops() {
    agrees(
        "local found\nfor i = 1, 1000 do if i * i > 500 then found = i break end end\nprint(found)",
        "23\n",
    );
}

#[test]
fn counts_down_and_skips_empty_ranges() {
    agrees(
        "local t = 0\nfor i = 100, 1, -3 do t = t + i end\nfor i = 10, 1 do t = t + 1000 end\nprint(t)",
        "1717\n",
    );
}

#[test]
fn runs_nested_and_inner_while_loops() {
    agrees(
        "local t = 0\nfor round = 1, 40 do\n  for i = 1, 40 do t = t + round * i end\n  local j = 0\n  while j < 3 do j = j + 1 end\n  t = t + j\nend\nprint(t)",
        "672520\n",
    );
}

#[test]
fn copies_constants_and_moves() {
    agrees(
        "local a, b, c, d\nfor i = 1, 64 do a = i; b = 'k'; c = true; d = 2.5 end\nprint(a, b, c, d)",
        "64\tk\ttrue\t2.5\n",
    );
}

#[test]
fn takes_modulo_of_negative_numbers() {
    agrees(
        "local t = 0\nfor i = -50, 50 do t = t + i % 7 end\nlocal u = 0\nlocal m = -7\nfor i = 1, 50 do u = u + i % m end\nprint(t, u)",
        "301\t-153\n",
    );
}

#[test]
fn writes_non_scalars_into_arrays() {
    agrees(
        "local t = {}\nfor i = 1, 64 do t[i] = { i } end\nlocal s = 0\nfor i = 1, 64 do s = s + t[i][1] end\nprint(s)",
        "2080\n",
    );
}

#[test]
fn stores_into_constant_indices() {
    agrees(
        "local t = { 0, 0, 0 }\nfor i = 1, 100 do t[2] = i; t[3] = t[2] + t[1] end\nprint(t[1], t[2], t[3])",
        "0\t100\t100\n",
    );
}

#[test]
fn reports_errors_from_inside_compiled_loops() {
    agrees(
        "local t = 0\nfor i = 1, 100 do if i == 60 then t = t + nil end t = t + i end",
        "error: jit:2: attempt to perform arithmetic on a nil value\n",
    );
}

#[test]
fn keeps_loop_variables_after_side_exits() {
    agrees(
        "local out = {}\nfor i = 1, 100 do\n  local v = i\n  if i % 10 == 0 then v = tostring(i) end\n  out[#out + 1] = v\nend\nprint(#out, out[10], out[99])",
        "100\t10\t99\n",
    );
}

#[test]
fn compiles_hot_functions_with_branches() {
    agrees(
        "local function clamp(x, low, high)\n  local y = x * 3 + 1\n  if y < low then return low end\n  if y > high then return high end\n  return y\nend\nlocal total = 0\nfor i = 1, 500 do total = total + clamp(i % 50, 10, 100) end\nprint(total)",
        "33350\n",
    );
}

#[test]
fn leaves_compiled_functions_for_floats() {
    agrees(
        "local function step(x) local y = x + 1 local z = y * 2 return z - 3 end\nlocal total = 0\nfor i = 1, 300 do\n  if i > 200 then total = total + step(i + 0.5) else total = total + step(i) end\nend\nprint(total)",
        "90100.0\n",
    );
}

#[test]
fn resumes_compiled_functions_after_calls() {
    agrees(
        "local function double(x) return x * 2 end\nlocal function work(n)\n  local a = n + 1\n  local b = a * 3\n  local c = double(b)\n  local d = c + a\n  local e = d % 7\n  return e + double(d)\nend\nlocal total = 0\nfor i = 1, 400 do total = total + work(i) end\nprint(total)",
        "1128400\n",
    );
}

#[test]
fn recurses_through_compiled_functions() {
    agrees(
        "local function fib(n) if n < 2 then return n end return fib(n - 1) + fib(n - 2) end\nprint(fib(22))",
        "17711\n",
    );
}

#[test]
fn reads_tables_in_compiled_functions() {
    agrees(
        "local items = {}\nfor i = 1, 100 do items[i] = i end\nlocal function pick(t, i) local j = i % 100 + 1 local v = t[j] t[j] = v + 1 return v end\nlocal total = 0\nfor i = 1, 1000 do total = total + pick(items, i) end\nprint(total)",
        "55000\n",
    );
}

#[test]
fn reports_errors_after_compiled_function_entry() {
    agrees(
        "local function check(x) local y = x + 1 local z = y * 2 if z > 400 then error('too big: ' .. z) end return z end\nlocal ok, message = pcall(function() local total = 0 for i = 1, 300 do total = total + check(i) end return total end)\nprint(ok, message)",
        "false\tjit:1: too big: 402\n",
    );
}

#[test]
fn floor_divides_in_while_and_repeat_loops() {
    agrees(
        "local function walk(n) local x, steps = n, 0 repeat if x % 2 == 0 then x = x // 2 else x = 3 * x + 1 end steps = steps + 1 until x == 1 return steps end\nlocal total = 0\nfor i = 1, 2000 do total = total + walk(i) end\nlocal i, down = 0, 0\nwhile i < 500 do i = i + 1 down = down + (-i) // 3 + i // 7 end\nprint(total, down)",
        "134103\t-24238\n",
    );
}

#[test]
fn inlines_local_functions_into_loops() {
    agrees(
        "local function clamp(x, low, high)\n  local y = x * 3 + 1\n  if y < low then return low end\n  if y > high then return high end\n  return y\nend\nlocal total = 0\nfor i = 1, 2000 do total = total + clamp(i % 50, 10, 100) end\nprint(total)",
        "133400\n",
    );
}

#[test]
fn inlines_closed_upvalue_functions() {
    agrees(
        "local function make()\n  local function square(x) return x * x end\n  return function(n) local total = 0 for i = 1, n do total = total + square(i % 100) end return total end\nend\nlocal run = make()\nprint(run(3000), run(10))",
        "9850500\t385\n",
    );
}

#[test]
fn leaves_inlined_code_when_the_callee_changes() {
    agrees(
        "local function inc(x) return x + 1 end\nlocal function dbl(x) return x * 2 end\nlocal f = inc\nlocal total = 0\nfor i = 1, 400 do\n  if i == 200 then f = dbl end\n  total = total + f(i)\nend\nprint(total)",
        "140699\n",
    );
}

#[test]
fn leaves_inlined_code_for_float_arguments() {
    agrees(
        "local function step(x) local y = x + 1 return y * 2 end\nlocal total = 0\nfor i = 1, 300 do\n  local v = i\n  if i > 150 then v = i + 0.5 end\n  total = total + step(v)\nend\nprint(total)",
        "91050.0\n",
    );
}

#[test]
fn inlines_calls_made_as_statements() {
    agrees(
        "local count = 0\nlocal function touch(x) local y = x + 1 end\nlocal function nothing(x) end\nlocal total = 0\nfor i = 1, 500 do touch(i) nothing(i) total = total + i end\nprint(total, nothing(1))",
        "125250\n",
    );
}

#[test]
fn reports_errors_from_inlined_code() {
    agrees(
        "local function make()\n  local function add(x, y) return x + y end\n  return function(values) local total = 0 for i = 1, 100 do total = total + add(i, values[i]) end return total end\nend\nlocal run = make()\nlocal values = {}\nfor i = 1, 100 do values[i] = i end\nvalues[77] = {}\nprint(pcall(run, values))",
        "false\tjit:2: attempt to perform arithmetic on a table value (local 'y')\n",
    );
}

#[test]
fn inlines_math_intrinsics() {
    agrees(
        "local total = 0\nfor i = 1, 3000 do\n  local x = i % 200 - 100\n  total = total + math.abs(x) + math.max(x, 7) + math.min(x, -3) + math.floor(x) + math.ceil(i) + math.tointeger(i)\nend\nprint(total)",
        "9156375\n",
    );
}

#[test]
fn leaves_inlined_intrinsics_for_floats() {
    agrees(
        "local total = 0\nfor i = 1, 400 do\n  local x = i\n  if i > 300 then x = i + 0.25 end\n  total = total + math.floor(x) + math.abs(-x) + math.max(x, 50)\nend\nprint(total)",
        "241875.0\n",
    );
}

#[test]
fn respects_reassigned_library_functions() {
    agrees(
        "local real = math.floor\nlocal function run(n) local total = 0 for i = 1, n do total = total + math.floor(i) end return total end\nlocal before = run(300)\nmath.floor = function(x) return x * 1000 end\nlocal after = run(300)\nmath.floor = real\nprint(before, after, run(300))",
        "45150\t45150000\t45150\n",
    );
}

#[test]
fn inlines_aliased_intrinsics_and_global_functions() {
    agrees(
        "local max = math.max\nfunction twice(x) return x * 2 end\nlocal total = 0\nfor i = 1, 2000 do total = total + max(i % 9, 4) + twice(i) math.abs(i) end\nprint(total)",
        "4012220\n",
    );
}
