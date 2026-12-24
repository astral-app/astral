use std::cell::Cell;
use std::rc::Rc;

use astral_pluto_vm::{Error, HookMask, Vm, display};

const SLICE: u32 = 5000;
const SLICES: u32 = 40;
const LIMIT: usize = 8 << 20;

fn run(source: &str, lines: bool) -> (Result<String, String>, u32) {
    let mut vm = Vm::new();
    let spent = Rc::new(Cell::new(0));
    let counted = spent.clone();
    vm.set_memory_limit(LIMIT);
    vm.set_hook(
        Some(Rc::new(move |vm: &mut Vm, event| {
            if matches!(event, astral_pluto_vm::HookEvent::Line(_)) {
                return Ok(());
            }

            counted.set(counted.get() + 1);

            if counted.get() > SLICES {
                let place = vm.where_at(0).unwrap_or_default();
                return Err(Error::message(format!("{place}budget spent")));
            }

            Ok(())
        })),
        HookMask {
            count: SLICE,
            lines,
        },
    );

    let outcome = match vm.run(source.as_bytes(), "=metering") {
        Ok(results) => Ok(results.iter().map(display).collect::<Vec<_>>().join(" ")),
        Err(error) => Err(display(&error.value())),
    };

    (outcome, spent.get())
}

#[test]
fn work_inside_built_in_functions_spends_the_budget() {
    for body in [
        "return ('a'):rep(400):find('.-.-.-b')",
        "return ('a'):rep(4000):match('.-.-b')",
        "return ('a'):rep(400):gsub('.-.-.-b', '')",
        "for part in ('a'):rep(400):gmatch('.-.-.-b') do end",
        "return ('a'):rep(400):rfind('.-.-b')",
        "return ('x'):rep(100000):find('[' .. ('ab'):rep(50000) .. ']')",
        "local s = ('('):rep(100000) return s:find('%b()')",
        "local s = ('a'):rep(1000000) while true do s:upper() end",
        "local s = ('a'):rep(1000000) while true do s:reverse() end",
        "local s = ('a'):rep(1000000) while true do s:find('b', 1, true) end",
        "local s = ('a'):rep(1000000) while true do s:find('b') end",
        "local s = ('a'):rep(1000000) while true do local t = s .. 'b' end",
        "local s = ('a'):rep(1000000) while true do local t = s:sub(2) end",
        "while true do local s = ('a'):rep(1000000) end",
        "local s = ('a'):rep(1000000) while true do ('%s'):format(s) end",
        "local s = ('a'):rep(100000) while true do ('%q'):format(s) end",
        "local s = ('a'):rep(1000000) while true do table.concat({ s, s }) end",
        "local s = ('a'):rep(1000000) while true do utf8.len(s) end",
        "local s = ('a'):rep(1000000) while true do s:strip('a') end",
        "local s = ('a'):rep(10000) return s:levenshtein(s)",
        "local s = ('1'):rep(1000000) while true do tonumber(s) end",
        "local s = 'return ' .. ('1+'):rep(10000) .. '1' while true do load(s) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.insert(t, 1, 0) table.remove(t, 1) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.clone(t) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.unpack(t) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.sort(t) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.contains(t, 'z') end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do table.keys(t) end",
        "local t = table.pack(('a'):rep(10000):byte(1, -1)) while true do dumpvar(t) end",
        "while true do range(100000) end",
    ] {
        for lines in [false, true] {
            let (outcome, _) = run(body, lines);
            let message = outcome.expect_err(body);
            assert_eq!(message, "metering:1: budget spent", "{body}");
        }
    }
}

#[test]
fn everyday_work_stays_far_from_the_budget() {
    for body in [
        "local s = ('hello world, how are you? '):rep(400) local n = 0 for word in s:gmatch('%a+') do n = n + 1 end return n",
        "return #('some text  '):rep(1000):gsub('%s+$', '')",
        "return #('a <b> c </b> '):rep(500):gsub('<(.-)>', '[%1]')",
        "local t = {} for i = 1, 500 do t[i] = ('%d: %s'):format(i, 'name') end return #table.concat(t, ', ')",
        "local t = {} for i = 1, 200 do t[i] = { id = i } end return #table.clone(t)",
    ] {
        let (outcome, spent) = run(body, false);
        outcome.expect(body);
        assert!(spent <= SLICES / 10, "{body}: {spent}");
    }
}

#[test]
fn a_spent_budget_can_be_caught_once() {
    let (outcome, spent) = run(
        "local ok = pcall(string.find, ('a'):rep(400), '.-.-.-b') assert(not ok) while true do end",
        false,
    );
    assert_eq!(outcome, Err("metering:1: budget spent".to_owned()));
    assert_eq!(spent, SLICES + 2);
}

#[test]
fn a_table_that_holds_itself_twice_is_copied_once() {
    let source = "
        local t, shared = { 1, 2 }, { 3 }
        t.a, t.b, t.c, t.d = t, t, shared, shared
        local copy = table.clone(t)
        assert(copy ~= t and copy.a == copy and copy.b == copy)
        assert(copy.c == copy.d and copy.c ~= shared and copy.c[1] == 3)
        local shallow = table.clone(t, 1)
        assert(shallow ~= t and shallow.a == t and shallow.c == shared)
        local nested = { { { 1 } } }
        local two = table.clone(nested, 2)
        assert(two[1] ~= nested[1] and two[1][1] == nested[1][1])
        return #copy
    ";
    assert_eq!(run(source, false).0, Ok("2".to_owned()));
}

#[test]
fn a_repeated_item_at_the_end_matches_like_before() {
    let source = r"
        assert(('ab  '):gsub('%s+$', '') == 'ab' and ('ab'):gsub('%s+$', '') == 'ab')
        assert(('  a b  '):match('^%s*(.-)%s*$') == 'a b')
        assert(('a1b22'):match('%d+$') == '22' and ('a1b'):match('%d+$') == nil)
        assert(('a1b22'):find('%d*$') == 4 and ('a1b'):find('%d*$') == 4)
        assert(('aXbXX'):gsub('X*$', '-') == 'aXb-')
        assert(('x\\'):find('[%s\\]+$') == 2 and ('  '):gsub('%s*$', '.') == '.')
        return true
    ";
    assert_eq!(run(source, false).0, Ok("true".to_owned()));
}

#[test]
fn a_match_outside_a_program_ends_too() {
    use astral_pluto_vm::pattern::is_match;

    assert!(is_match(
        b"/channels/1/messages",
        b"^/channels/%d+/messages$"
    ));
    assert!(is_match(b"/channels/1/messages", b"/mes"));
    assert!(!is_match(b"/channels/1/messages", b"[a"));
    assert!(!is_match(&b"a".repeat(4096), b"^.-.-.-.-b"));
}
