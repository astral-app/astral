use std::sync::{Mutex, PoisonError};

use astral_lua::branches::{self, BranchKind, Operand, Reached};
use astral_lua::handle::Lua;
use astral_lua::platform_constants;
use astral_lua::sandbox::{Sandbox, astral_lua_sandbox_free, astral_lua_sandbox_new};

static ONE_HUNT: Mutex<()> = Mutex::new(());

fn answer(source: &str) -> Result<Option<String>, String> {
    let sandbox: *mut Sandbox = astral_lua_sandbox_new(8 << 20, 40, 5000);
    let state = unsafe { astral_lua::sandbox::astral_lua_sandbox_state(sandbox) };
    let mut lua = unsafe { Lua::from_raw(state) };
    branches::install(&mut lua);
    let failed = unsafe { (*sandbox).load_source(source.as_bytes(), b"probe") }
        .or_else(|| unsafe { (*sandbox).call(0, 1) });
    let answered = match failed {
        Some(error) => Err(String::from_utf8_lossy(&error).into_owned()),
        None => Ok(lua.text(-1)),
    };
    unsafe { astral_lua_sandbox_free(sandbox) };

    answered
}

fn hunted(source: &str) -> (Result<Option<String>, String>, Reached) {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_hunting(true);
    let marked = branches::mark("probe", source);
    assert_eq!(marked.lines().count(), source.lines().count());
    let answered = answer(&marked);
    let reached = branches::drain();
    branches::set_hunting(false);

    (answered, reached)
}

fn without_name(error: String) -> String {
    error
        .split_once(" (")
        .map_or(error.clone(), |(before, _)| before.to_owned())
}

#[test]
fn marked_code_answers_and_fails_as_before() {
    for source in [
        "local a, b = nil, 'x'\nreturn a and a.id or b",
        "local fn two() return 'a', 'b' end\nif two() then return select('#', two()) end",
        "local t = setmetatable({}, { __eq = || -> true, __lt = || -> true })\nreturn tostring(t < setmetatable({}, getmetatable(t)))",
        "local n = 0\nwhile n < 5 do n += 1 end\nreturn n",
        "local n = 0\nrepeat local done = n > 3; n += 1 until done\nreturn n",
        "return (4 > 3) ? 'yes' : 'no'",
        "local text = 'hello world'\nreturn text:find('world', 1, true)",
        "local text = 'hello'\nreturn text:match 'l+'",
        "return ('a,b'):find(',') == 2 and 'second' or 'other'",
        "local author\nif 1 == 1 and author.id == 4 then return 'x' end",
        "local content\nif content:find('x') then return 'x' end",
        "return 1 < 'a'",
        "local fn none() end\nreturn tostring(none() == nil)",
    ] {
        assert_eq!(
            hunted(source).0.map_err(without_name),
            answer(source).map_err(without_name),
            "{source}"
        );
    }
}

#[test]
fn both_sides_and_the_compared_values_are_reported() {
    let source =
        "local out = {}\nfor _, word in ipairs({ 'cat', 'dog' }) do\n\tif word == 'dog' then out[1] = word end\nend\nreturn out[1]";
    let (answered, reached) = hunted(source);
    assert_eq!(answered, Ok(Some("dog".to_owned())));
    let sides: Vec<bool> = reached.sides.iter().map(|(_, side)| *side).collect();
    assert_eq!(sides, [false, true]);
    let text = |word: &str| Operand::Text(word.to_owned());
    let pairs: Vec<_> = reached
        .pairs
        .into_iter()
        .map(|(_, left, right)| (left, right))
        .collect();
    assert_eq!(
        pairs,
        [(text("cat"), text("dog")), (text("dog"), text("dog"))]
    );
}

#[test]
fn a_reloaded_chunk_keeps_its_numbers_and_lines() {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_hunting(true);
    let source = "local x = 1\nif x > 0 then x = 2 end\nreturn x";
    let first = branches::mark("probe", source);
    branches::mark("other", "return 1 and 2");
    assert_eq!(branches::mark("probe", source), first);
    let sites = branches::sites();
    branches::set_hunting(false);
    let kinds: Vec<_> = sites.iter().map(|site| (site.kind, site.line)).collect();
    assert_eq!(
        kinds,
        [
            (BranchKind::If, 2),
            (BranchKind::Comparison, 2),
            (BranchKind::And, 1)
        ]
    );
}

#[test]
fn every_addon_still_compiles_when_marked() {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_hunting(true);
    let addons = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/addons/plugins");
    let mut marked_addons = 0;

    for entry in std::fs::read_dir(addons).expect("the addons").flatten() {
        let path = entry.path().join("main.lua");
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let marked = branches::mark(&path.display().to_string(), &source);
        marked_addons += usize::from(marked != source);
        let sandbox = astral_lua_sandbox_new(64 << 20, 40, 5000);
        let constants =
            platform_constants::source_for(marked.as_bytes(), platform_constants::current());
        let failed = unsafe { (*sandbox).load_source(&constants, b"probe") };
        unsafe { astral_lua_sandbox_free(sandbox) };
        assert_eq!(
            failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
            None,
            "{}",
            path.display()
        );
    }

    branches::set_hunting(false);
    assert!(marked_addons > 80, "{marked_addons}");
}
