use astral_pluto_vm::run_to_string;

const BOX: &str = "local box = { value = 0, function set(value, extra) self.value = value + (extra ?? 0) return self.value end } ";

#[test]
fn piping_into_a_method_keeps_every_argument() {
    for (call, printed) in [
        ("print((5) |> box:set)", "5\n"),
        ("print((5) |> box:set|16|)", "21\n"),
        ("print((|| -> 69)() |> box:set|1|)", "70\n"),
        ("print((|| -> 69)() |> box:set)", "69\n"),
        (
            "local t = { a = { b = 4 } } print(1, t.a.b |> box:set|2|, 9)",
            "1\t6\t9\n",
        ),
        ("local n print((n or 3) |> box:set|2|)", "5\n"),
        ("print((1) |> box:set |> box:set|2| |> box:set)", "3\n"),
    ] {
        assert_eq!(
            run_to_string(format!("{BOX}{call}").as_bytes(), "@pipes"),
            printed,
            "{call}"
        );
    }
}
