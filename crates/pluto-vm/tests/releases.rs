use astral_pluto_vm::{Vm, display};

fn passes(source: &str) {
    if let Err(error) = Vm::new().run(source.as_bytes(), "=releases") {
        panic!("{}", display(&error.value()));
    }
}

const HELD: &str = "
    local function held()
        collectgarbage() collectgarbage()
        return collectgarbage('count')
    end
    local before = held()
";

fn keeps_little(work: &str) {
    passes(&format!(
        "{HELD} {work} local kept = held() - before assert(kept < 40, kept) return t"
    ));
}

#[test]
fn a_queue_takes_room_for_what_it_holds() {
    keeps_little(
        "local t, first = {}, 1
        for i = 1, 200000 do
            t[#t + 1] = i
            if i > 11 then assert(t[first] == first) t[first] = nil first = first + 1 end
        end
        assert(#t == 200000 and t[#t] == 200000 and t[first - 1] == nil)
        local count = 0
        for key, value in pairs(t) do assert(key == value) count = count + 1 end
        assert(count == 11)",
    );
}

#[test]
fn an_emptied_table_gives_its_memory_back() {
    keeps_little(
        "local t = {}
        for i = 1, 50000 do t['key' .. i] = i end
        for key in pairs(t) do t[key] = nil end
        assert(next(t) == nil)",
    );
    keeps_little(
        "local t = {}
        for i = 1, 50000 do t['key' .. i] = i end
        for i = 1, 49990 do t['key' .. i] = nil end
        t.one = 1",
    );
    keeps_little(
        "local t = {}
        for i = 1, 200000 do t[i] = i end
        while #t > 10 do t[#t] = nil end",
    );
}

#[test]
fn a_list_filled_from_the_back_is_kept_once() {
    passes(&format!(
        "{HELD} local t = {{}} for i = 100000, 1, -1 do t[i] = i end
        assert(#t == 100000)
        local kept = held() - before
        assert(kept < 2100, kept) return t"
    ));
}

#[test]
fn a_removed_key_is_let_go() {
    passes(
        "local weak = setmetatable({}, { __mode = 'k' })
        local t, key = {}, {}
        weak[key] = true t[key] = true t[key] = nil key = nil
        collectgarbage()
        assert(next(weak) == nil) return t",
    );
}

#[test]
fn a_list_may_be_used_from_both_ends() {
    passes(
        "local t, first, last = {}, 1, 0
        local seed = 1
        for i = 1, 100000 do
            seed = (seed * 1103515245 + 12345) % 2147483648
            local turn = (seed >> 8) % 8
            if first > last or turn < 3 then
                last = last + 1 t[last] = last
            elseif turn < 7 then
                assert(t[first] == first) t[first] = nil first = first + 1
            else
                assert(t[last] == last) t[last] = nil last = last - 1
            end
            if first <= last then
                local border = #t
                assert(border == last or t[border + 1] == nil, border)
            end
        end
        for i = first, last do assert(t[i] == i) end",
    );
}

#[test]
fn clearing_while_walking_reaches_every_key() {
    passes(
        "for _, size in ipairs({ 1, 5, 8, 9, 70, 1000 }) do
            local t = {}
            for i = 1, size do t[i] = i t['k' .. i] = i t[{}] = i end
            local seen = 0
            for key in pairs(t) do t[key] = nil seen = seen + 1 end
            assert(seen == size * 3, seen)
            assert(next(t) == nil and #t == 0)
            t.a = 1
            assert(next(t) == 'a' and next(t, 'a') == nil)
            assert(not pcall(next, t, 'gone'))
        end",
    );
}

#[test]
fn many_clean_up_handlers_are_added_in_no_time() {
    let started = std::time::Instant::now();
    passes(
        "local meta, called, kept = { __gc = function() end }, 0, {}
        meta.__gc = function() called = called + 1 end
        for i = 1, 50000 do kept[i] = setmetatable(setmetatable({}, meta), meta) end
        assert(called == 0)
        kept = nil
        collectgarbage()
        assert(called == 50000, called)",
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

const SHIFTED_ONE_BY_ONE: &str = "
    local function insert(t, at, value)
        for i = #t + 1, at + 1, -1 do t[i] = t[i - 1] end
        t[at] = value
    end
    local function remove(t, at)
        local size, removed = #t, t[at]
        for i = at, size - 1 do t[i] = t[i + 1] end
        t[size] = nil
        return removed
    end
";

#[test]
fn lists_moved_as_a_block_match_lists_moved_one_by_one() {
    passes(&format!(
        "{SHIFTED_ONE_BY_ONE}
        local seed = 1
        local function below(limit)
            seed = (seed * 1103515245 + 12345) % 2147483648
            return (seed >> 8) % limit
        end
        for round = 1, 60 do
            local moved, copied = {{ named = true }}, {{ named = true }}
            for step = 1, 300 do
                local at = below(#moved + 1) + 1
                if below(5) < 3 then
                    local value = below(2) == 0 and {{ step }} or step
                    table.insert(moved, at, value) insert(copied, at, value)
                elseif #moved > 0 then
                    at = math.min(at, #moved)
                    assert(table.remove(moved, at) == remove(copied, at))
                end
                assert(#moved == #copied)
            end
            for i = 1, #copied do assert(moved[i] == copied[i], i) end
            local count = 0
            for _ in pairs(moved) do count = count + 1 end
            assert(count == #copied + 1)
        end"
    ));
}

#[test]
fn moving_a_list_still_asks_its_metamethods() {
    passes(
        "local reads, writes = 0, 0
        local inner = { 1, 2, 3 }
        local list = setmetatable({}, {
            __len = function() return #inner end,
            __index = function(_, key) reads = reads + 1 return inner[key] end,
            __newindex = function(_, key, value) writes = writes + 1 inner[key] = value end,
        })
        table.insert(list, 1, 0)
        assert(table.concat(inner, ',') == '0,1,2,3' and writes == 4)
        assert(table.remove(list, 1) == 0)
        assert(table.concat(inner, ',') == '1,2,3' and reads >= 4)
        local short = setmetatable({ 1, 2, 3, 4 }, { __len = function() return 2 end })
        table.insert(short, 1, 0)
        assert(rawget(short, 1) == 0 and rawget(short, 3) == 2 and rawget(short, 4) == 4)
        assert(table.remove(short, 1) == 0 and rawget(short, 4) == 4)",
    );
}

#[test]
fn a_list_with_gaps_or_its_end_elsewhere_is_moved_whole() {
    passes(
        "local gaps = { 1, nil, 3 }
        table.insert(gaps, 1, 0)
        assert(gaps[1] == 0 and gaps[2] == 1 and gaps[3] == nil and gaps[4] == 3)
        table.remove(gaps, 4)
        assert(#gaps == 2 and next(gaps, 2) == nil)
        local back = {}
        for i = 6, 1, -1 do back[i] = i end
        table.insert(back, 2, 'new')
        assert(#back == 7 and back[2] == 'new' and back[7] == 6)
        assert(table.remove(back, 1) == 1 and back[1] == 'new' and #back == 6)
        table.insert(back, 1, nil)
        assert(back[1] == nil and back[2] == 'new' and back[7] == 6)
        local queue = {}
        for i = 1, 1000 do table.insert(queue, i) if i > 5 then assert(table.remove(queue, 1) == i - 5) end end
        assert(#queue == 5)
        assert(not pcall(table.insert, queue, 7, 1) and not pcall(table.remove, queue, 7))
        assert(table.remove(queue, 6) == nil and #queue == 5)",
    );
}

#[test]
fn select_gives_the_arguments_from_a_place_on() {
    passes(
        "local function all(...) return table.pack(select(...)) end
        local three = all(2, 'a', 'b', 'c')
        assert(three.n == 2 and three[1] == 'b' and three[2] == 'c')
        assert(all(4, 'a', 'b', 'c').n == 0 and all(1 << 40, 'a').n == 0)
        assert((select(3, 'a', 'b', 'c')) == 'c' and (select(4, 'a', 'b', 'c')) == nil)
        local first, second, third = select(2, 'a', 'b', 'c')
        assert(first == 'b' and second == 'c' and third == nil)
        assert(select(-1, 'a', 'b', 'c') == 'c' and select('2', 'a', 'b') == 'b')
        assert(not pcall(select, 0, 'a') and not pcall(select, -2, 'a'))
        local function sum(...) local total = 0 for i = 1, select('#', ...) do total = total + select(i, ...) end return total end
        for _ = 1, 200 do assert(sum(1, 2, 3, 4, 5) == 15) end
        local list = { select(2, 1, 2, 3) }
        assert(#list == 2 and list[2] == 3 and math.max(select(2, 9, 1, 5)) == 5)",
    );
}
