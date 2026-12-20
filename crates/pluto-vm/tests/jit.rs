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
