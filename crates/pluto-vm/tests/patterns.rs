use astral_pluto_vm::pattern::is_match;
use astral_pluto_vm::{Vm, display};

const SEARCH: &str = r#"
local pieces = { "a", "b", "%a", "%A", "%s", "%d", "%w", "%W", "%p", ".", "[ab]", "[^ab]", "[a-c%d]", "%%", "%.", "()", "$", "%f[%w]", "%b()", "-" }
local suffixes = { "", "", "", "+", "*", "-", "?" }
local letters = { "a", "b", "c", "A", " ", "1", ".", "(", ")", "-", "%", "\0" }
local seed = 7
local function pick(list)
	seed = (seed * 1103515245 + 12345) % 2147483648
	return list[(seed >> 8) % #list + 1]
end
local function build(list, most)
	local out = ""
	for _ = 1, #most do out = out .. pick(list) end
	return out
end
local function slow_find(text, pattern)
	for start = 1, #text + 1 do
		local ok, from, to = pcall(string.find, text, "^" .. pattern, start)
		if not ok then return "error" end
		if from then return from, to end
	end
end
local checked = 0
for round = 1, 20000 do
	local pattern = ""
	for _ = 1, round % 3 + 1 do
		pattern = pattern .. pick(pieces) .. pick(suffixes)
	end
	if round % 5 == 0 then pattern = "(" .. pattern .. ")" end
	local text = build(letters, ("x"):rep(round % 9))
	local from, to = slow_find(text, pattern)
	local ok, found, last = pcall(string.find, text, pattern)
	if from ~= "error" and ok then
		assert(found == from and last == to, pattern .. " in " .. text)
		local first
		for whole in text:gmatch("()" .. pattern) do first = whole break end
		assert(first == from, "gmatch " .. pattern .. " in " .. text)
		local position
		text:gsub("()" .. pattern, function(at) position = position or at end)
		assert(position == from, "gsub " .. pattern .. " in " .. text)
		checked = checked + 1
	else
		assert((from == "error") == not ok, "errors differ for " .. pattern .. " in " .. text)
	end
end
return checked
"#;

const REPLACE: &str = r#"
assert(("hello  "):gsub("%s+$", "") == "hello")
assert(("aXbXc"):gsub("X", "-") == "a-b-c")
assert(("aXbXc"):gsub("X", "-", 1) == "a-bXc")
assert(("abc"):gsub("", "-") == "-a-b-c-")
assert(("abc"):gsub("%w*", "x") == "x")
assert(("abc def"):gsub("%w+", "%0 %0", 1) == "abc abc def")
assert(("nothing"):gsub("z", "y") == "nothing")
assert(select(2, ("nothing"):gsub("z", "y")) == 0)
assert(("^a"):gsub("^^", "") == "a")
return true
"#;

#[test]
fn skipping_ahead_finds_the_same_matches() {
    let results = Vm::new()
        .run(SEARCH.as_bytes(), "search")
        .unwrap_or_else(|error| panic!("{}", display(&error.value())));
    assert!(results[0].int().is_some_and(|checked| checked > 10_000));
}

#[test]
fn replacing_keeps_the_text_between_matches() {
    Vm::new()
        .run(REPLACE.as_bytes(), "replace")
        .unwrap_or_else(|error| panic!("{}", display(&error.value())));
}

#[test]
fn a_match_outside_a_plugin_ends_even_when_the_pattern_never_would() {
    assert!(is_match(
        b"/channels/1/messages",
        b"^/channels/%d+/messages$"
    ));
    assert!(is_match(b"/channels/1/messages", b"messages"));
    assert!(!is_match(b"/channels/1/messages", b"^messages"));
    assert!(!is_match(b"/channels", b"[a"));

    let begun = std::time::Instant::now();
    assert!(!is_match(&[b'a'; 200], b"a*a*a*a*a*a*a*a*b"));
    assert!(begun.elapsed() < std::time::Duration::from_secs(2));
}
