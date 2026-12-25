use std::path::Path;

use astral_tools_checks::plugin_tests::run_test;

fn failure(name: &str, test: &str) -> String {
    let folder = std::env::temp_dir().join(format!(
        "astral-assert-values-{}-{name}",
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("case.lua");
    std::fs::write(&path, test).unwrap();
    let ran = run_test(&folder, &path, Path::new("main.lua"), "ios");
    std::fs::remove_dir_all(&folder).unwrap();

    ran.err().unwrap_or_default()
}

#[test]
fn a_failed_assert_shows_the_values_it_checked() {
    assert_eq!(
        failure(
            "length",
            "local toasts = {}\n\nassert(#toasts == 1, \"shows one toast\")"
        ),
        "line 3: shows one toast\n  #toasts == 1\n    #toasts is 0\n    toasts is {}"
    );
    assert_eq!(
        failure(
            "fields",
            "local sent = { { text = \"hi\", to = { 1, 2 } } }\nassert(#sent == 1 and sent[1].text == \"hey\"\n\tand sent[1].id == 4)"
        ),
        "line 2: assertion failed\n  sent[1].text == \"hey\"\n    sent[1].text is \"hi\""
    );
    assert_eq!(
        failure(
            "missing",
            "local user = { name = \"ivy\" }\nassert(user.nick or user.global)"
        ),
        "line 2: assertion failed\n  user.nick or user.global\n    user.nick is nil\n    user is { name = \"ivy\" }\n    user.global is nil"
    );
    assert_eq!(
        failure(
            "call",
            "local fn load_it() return nil, \"no such file\" end\nassert(load_it())"
        ),
        "line 2: no such file\n  load_it()\n    the result is nil"
    );
    let index = failure(
        "index",
        "local reply = {}\nassert(reply.author.name == \"ivy\")",
    );
    assert!(
        index.contains("case.lua:2: attempt to index a nil value (reply.author)"),
        "{index}"
    );
}

#[test]
fn an_assert_still_evaluates_each_part_once_and_stops_early() {
    let test = r#"
local order = {}
local fn seen(name, value) order[#order + 1] = name return value end
local box = setmetatable({}, { __index = fn(_, key) return seen(key, key) end })

assert(seen("a", true) and (seen("b", false) or seen("c", 3) == 3) and box.d == "d" and box["e"])
assert(table.concat(order, "") == "abcde")
order = {}
local ok = pcall(fn() assert(seen("a", false) and seen("b", true)) end)
assert(not ok and table.concat(order) == "a")

local first, second, third = assert(1, 2, 3)
assert(first == 1 and second == 2 and third == 3)
local missing = nil
assert(missing?.name.first == nil and #(missing ?? {}) == 0)

local caught, problem = pcall(fn() assert(false, { code = 7 }) end)
assert(not caught and problem.code == 7)
assert(pcall(fn() assert(table.map({ 1 }, fn(item) assert(item == 1) return item end)[1] == 1) end))
"#;

    assert_eq!(failure("order", test), "");
}
