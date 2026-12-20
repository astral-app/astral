fn run(source: &str) -> String {
    astral_pluto_vm::run_to_string(source.as_bytes(), "=values")
}

#[test]
fn keeps_integers_beyond_48_bits_exact() {
    let output = run(
        "local big = math.maxinteger\nprint(big, math.mininteger, big - 1, (1 << 47), -(1 << 47) - 1, 0x7fffffffffff + 1)",
    );
    assert_eq!(
        output,
        "9223372036854775807\t-9223372036854775808\t9223372036854775806\t140737488355328\t-140737488355329\t140737488355328\n"
    );
}

#[test]
fn wraps_integer_arithmetic_across_the_inline_range() {
    let output = run(
        "local x = (1 << 47) - 2\nlocal t = {}\nfor i = 1, 4 do x = x + 1; t[#t + 1] = x end\nprint(table.concat(t, ' '))\nprint(math.maxinteger + 1 == math.mininteger, math.mininteger - 1 == math.maxinteger)",
    );
    assert_eq!(
        output,
        "140737488355327 140737488355328 140737488355329 140737488355330\ntrue\ttrue\n"
    );
}

#[test]
fn finds_wide_integer_keys_built_separately() {
    let output = run(
        "local t = {}\nt[1 << 60] = 'a'\nlocal k = (1 << 59) * 2\nprint(t[k], rawequal(k, 1 << 60), k == (1 << 60) + 0.0)",
    );
    assert_eq!(output, "a\ttrue\ttrue\n");
}

#[test]
fn counts_for_loops_past_the_inline_range() {
    let output = run(
        "local n = 0\nfor i = math.maxinteger - 2, math.maxinteger do n = n + 1 end\nlocal last\nfor i = (1 << 47) - 1, (1 << 47) + 1 do last = i end\nprint(n, last)",
    );
    assert_eq!(output, "3\t140737488355329\n");
}

#[test]
fn keeps_nan_unequal_to_itself_and_floats_exact() {
    let output = run(
        "local nan = 0/0\nlocal t = {nan}\nprint(nan ~= nan, t[1] ~= t[1], 0.5 + 0.25, -0.0, 1/0, -1/0, math.type(2^53))",
    );
    assert_eq!(output, "true\ttrue\t0.75\t-0.0\tinf\t-inf\tfloat\n");
}

#[test]
fn compares_integers_with_equal_floats() {
    let output =
        run("local one, big = 1, 1 << 60\nprint(one == 1.0, big == 2.0^60, 3 == 3.5, 1.0 == one)");
    assert_eq!(output, "true\ttrue\tfalse\ttrue\n");
}

#[test]
fn runs_loops_whose_count_passes_the_inline_range() {
    let output = run(
        "local n = 0\nfor i = math.mininteger, math.maxinteger, 1 << 62 do n = n + 1 end\nlocal m = 0\nfor i = -(1 << 47), (1 << 47), 1 << 46 do m = m + 1 end\nprint(n, m)",
    );
    assert_eq!(output, "4\t5\n");
}
