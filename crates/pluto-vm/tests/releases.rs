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
