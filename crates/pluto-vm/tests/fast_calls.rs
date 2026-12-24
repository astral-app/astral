use astral_pluto_vm::{Vm, display};

const CALLS: &str = r#"
assert(type(nil) == "nil" and type(true) == "boolean" and type(1) == "number" and type(1.5) == "number")
assert(type("") == "string" and type({}) == "table" and type(print) == "function" and type(function() end) == "function")
assert(type(coroutine.create(print)) == "thread" and type(io and io.stdout or nil) == (io and "userdata" or "nil"))

local list = { 3, 1, 2 }
list:sort()
assert(list:concat(",") == "1,2,3")
local shadow = { sort = function() return "own" end, 1 }
assert(shadow:sort() == "own")
local class = setmetatable({}, { __index = { sort = function() return "class" end } })
assert(class:sort() == "class")
assert(("Ada"):lower() == "ada" and #("ab"):rep(3) == 6)
assert(not pcall(function() return ("x"):missing() end))

local seen = {}
for key, value in pairs({ a = 1, b = 2 }) do seen[key] = value end
assert(seen.a == 1 and seen.b == 2)
local function count(limit, at) if at < limit then return at + 1 end end
local total = 0
for value in count, 5, 0 do total = total + value end
assert(total == 15)
local callable = setmetatable({}, { __call = function(_, limit, at) if at < limit then return at + 1 end end })
total = 0
for value in callable, 4, 0 do total = total + value end
assert(total == 10)
for a, b, c, d in function(_, at) if at < 2 then return at + 1, "b" end end, nil, 0 do
	assert(b == "b" and c == nil and d == nil)
end

local ok, message = pcall(function() local x = string.rep() end)
assert(not ok and message:find("bad argument #1 to 'rep'", 1, true), message)
ok, message = pcall(function() for _ in 5 do end end)
assert(not ok and message:find("attempt to loop over a number value", 1, true), message)
ok, message = pcall(function() return "a" .. {} end)
assert(not ok and message:find("attempt to concatenate a table value", 1, true), message)
ok, message = pcall(function() table.sort({ 1, "a", 2 }) end)
assert(not ok and message:find("compare", 1, true), message)

local thread = coroutine.wrap(function()
	for value in coroutine.wrap(function() for i = 1, 3 do coroutine.yield(i) end end) do
		coroutine.yield(value * 2)
	end
	return "end"
end)
assert(thread() == 2 and thread() == 4 and thread() == 6 and thread() == "end")
local nested = coroutine.wrap(function() local a, b = coroutine.yield(1, 2) return a + b end)
local first, second = nested()
assert(first == 1 and second == 2 and nested(3, 4) == 7)
return true
"#;

#[test]
fn built_ins_behave_the_same_from_the_fast_loop() {
    Vm::new()
        .run(CALLS.as_bytes(), "calls")
        .unwrap_or_else(|error| panic!("{}", display(&error.value())));
}
