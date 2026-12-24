fn run(source: &str) -> String {
    astral_pluto_vm::run_to_string(source.as_bytes(), "=gc")
}

#[test]
fn cycles_are_collected_and_weak_values_drop() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "v" })
do
    local a, b = {}, {}
    a.other, b.other = b, a
    seen[1], seen[2] = a, b
end
collectgarbage()
print(seen[1] == nil, seen[2] == nil)
"#);

    assert_eq!(output, "true\ttrue\n");
}

#[test]
fn reachable_values_survive_a_collection() {
    let output = run(r#"
local keep = { name = "kept" }
keep.self = keep
local seen = setmetatable({ keep }, { __mode = "v" })
collectgarbage()
print(seen[1] == keep, keep.self.name)
"#);

    assert_eq!(output, "true\tkept\n");
}

#[test]
fn closures_that_capture_themselves_are_collected() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "k" })
do
    local recurse
    recurse = function() return recurse end
    seen[recurse] = true
end
collectgarbage()
print(next(seen) == nil)
"#);

    assert_eq!(output, "true\n");
}

#[test]
fn finalizers_run_once_for_unreachable_tables() {
    let output = run(r#"
local log = {}
do
    local object = setmetatable({ name = "object" }, { __gc = function(self) log[#log + 1] = self.name end })
    object.loop = object
end
collectgarbage()
collectgarbage()
print(#log, log[1])
local live = setmetatable({}, { __gc = function() log[#log + 1] = "live" end })
collectgarbage()
print(#log, live ~= nil)
"#);

    assert_eq!(output, "1\tobject\n1\ttrue\n");
}

#[test]
fn weak_keys_are_ephemerons() {
    let output = run(r#"
local cache = setmetatable({}, { __mode = "k" })
local kept = {}
cache[kept] = { back = kept }
do
    local dropped = {}
    cache[dropped] = { back = dropped }
end
collectgarbage()
local count = 0
for _ in pairs(cache) do count += 1 end
print(count, cache[kept].back == kept)
"#);

    assert_eq!(output, "1\ttrue\n");
}

#[test]
fn values_held_by_suspended_coroutines_survive() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "v" })
local worker = coroutine.create(function()
    local held = { "held" }
    seen[1] = held
    coroutine.yield()
    return held[1]
end)
coroutine.resume(worker)
collectgarbage()
print(seen[1] ~= nil, select(2, coroutine.resume(worker)))
"#);

    assert_eq!(output, "true\theld\n");
}

#[test]
fn automatic_collections_bound_cyclic_garbage() {
    let output = run(r#"
for index = 1, 200000 do
    local node = {}
    node.self = node
end
print(collectgarbage("count") < 2048)
"#);

    assert_eq!(output, "true\n");
}

#[test]
fn copied_references_are_released_exactly_once() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "v" })
do
    local values = { {}, function() end, coroutine.create(function() end), print }
    local copies = {}
    for round = 1, 100 do
        for index, value in ipairs(values) do
            local copy = value
            local function capture() return copy end
            copies[index] = capture()
            copies[index] = values[index]
        end
    end
    for index, value in ipairs(values) do
        seen[index] = value
    end
end
collectgarbage()
print(seen[1], seen[2], seen[3], seen[4] == print)
"#);

    assert_eq!(output, "nil\tnil\tnil\ttrue\n");
}

#[test]
fn called_functions_are_released_after_quick_returns() {
    let output = run(r##"
local seen = setmetatable({}, { __mode = "v" })
do
    local iterator = function(_, index) if index < 3 then return index + 1 end end
    local variadic = function(...) return select("#", ...) end
    local callable = setmetatable({}, { __call = function(_, value) return value end })
    seen[1], seen[2], seen[3] = iterator, variadic, callable
    local total = 0
    for index in iterator, nil, 0 do total = total + index end
    total = total + variadic(1, 2, 3) + callable(4)
    print(total)
end
collectgarbage()
print(seen[1], seen[2], seen[3])
"##);

    assert_eq!(output, "13\nnil\tnil\tnil\n");
}

#[test]
fn array_references_are_released_exactly_once() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "v" })
local total = 0
do
    local items = {}
    for index = 1, 200 do
        items[index] = index % 2 == 0 and { index } or index
    end
    items[2] = 7
    items[3] = { 3 }
    table.remove(items)
    for index, value in ipairs(items) do
        if type(value) == "table" then
            seen[index] = value
            total = total + value[1]
        else
            total = total + value
        end
    end
end
collectgarbage()
print(total, next(seen))
"#);

    assert_eq!(output, "19905\tnil\n");
}

#[test]
fn values_outlive_their_vm() {
    let mut vm = astral_pluto_vm::Vm::new();

    let Ok(kept) = vm.run(
        b"local log = {} setmetatable({}, { __gc = function() log[1] = 1 end }) return { log, function() return log end }, {}",
        "=kept",
    ) else {
        panic!("the chunk does not run");
    };

    drop(vm);

    let mut other = astral_pluto_vm::Vm::new();
    assert!(
        other
            .run(b"kept = {} for i = 1, 10 do kept[i] = {} end", "=other")
            .is_ok()
    );
    drop(kept);
    other.collect_garbage();
}

#[test]
fn wrapped_coroutines_that_hold_themselves_are_collected() {
    let output = run(r#"
local seen = setmetatable({}, { __mode = "k" })
do
    local step
    step = coroutine.wrap(function() coroutine.yield(step) end)
    step()
    seen[step] = true
    local held = {}
    held.step = coroutine.wrap(function() return held end)
    seen[held] = true
end
collectgarbage()
print(next(seen) == nil)
"#);

    assert_eq!(output, "true\n");
}

#[test]
fn a_wrapped_coroutine_in_use_survives_a_collection() {
    let output = run(r#"
local list = {}
for i = 1, 3 do
    local own = { i }
    list[i] = coroutine.wrap(function()
        while true do
            collectgarbage()
            own[1] += 1
            coroutine.yield(own[1])
        end
    end)
end
collectgarbage()
list[1]()
collectgarbage()
print(list[1](), list[2](), list[3]())
"#);

    assert_eq!(output, "3\t3\t4\n");
}

#[test]
fn a_variable_of_an_older_coroutine_is_found_after_many_newer_ones() {
    let output = run(r#"
local get, set
local older = coroutine.create(function()
    local value = 1
    get, set = function() return value end, function(to) value = to end
    coroutine.yield()
    return value
end)
coroutine.resume(older)
for i = 1, 5000 do coroutine.resume(coroutine.create(function() return i end)) end
set(get() + 6)
print(get(), coroutine.resume(older))
print(get())
"#);

    assert_eq!(output, "7\ttrue\t7\n7\n");
}
