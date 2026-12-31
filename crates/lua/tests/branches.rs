use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use astral_lua::branches::{self, BranchKind, Operand, Passed, Reached, Site};
use astral_lua::callbacks::handlers;
use astral_lua::platform_constants;
use astral_lua::sandbox::Sandbox;

static ONE_HUNT: Mutex<()> = Mutex::new(());

fn answer(source: &str) -> Result<Option<String>, String> {
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    branches::install(sandbox.lua());
    let failed = sandbox
        .load_source(source.as_bytes(), b"probe")
        .or_else(|| sandbox.call(0, 1));

    match failed {
        Some(error) => Err(String::from_utf8_lossy(&error).into_owned()),
        None => Ok(sandbox.lua().text(-1)),
    }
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

fn without_name(mut error: String) -> String {
    error.truncate(error.find(" (").unwrap_or(error.len()));

    error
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
    let source = "local out = {}\nfor _, word in ipairs({ 'cat', 'dog' }) do\n\tif word == 'dog' then out[1] = word end\nend\nreturn out[1]";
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
    every_addon_compiles();
    every_piece_of_syntax_compiles();
    branches::set_hunting(false);
}

#[test]
fn every_addon_still_compiles_when_followed() {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_following(true);
    every_addon_compiles();
    every_piece_of_syntax_compiles();
    branches::set_following(false);
}

fn every_piece_of_syntax_compiles() {
    let cases = include_str!("../../lint/tests/syntax/accepted.pluto").split("=====\n");

    for (index, case) in cases.enumerate() {
        let marked = branches::mark(&format!("case {index}"), case);
        let mut sandbox = Sandbox::new(64 << 20, 40, 5000);
        let failed = sandbox.load_source(marked.as_bytes(), b"probe");
        assert_eq!(
            failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
            None,
            "{marked}"
        );
    }
}

fn every_addon_compiles() {
    let addons = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/addons/plugins");
    let mut marked_addons = 0;

    for entry in std::fs::read_dir(addons).expect("the addons").flatten() {
        let path = entry.path().join("main.lua");

        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };

        let marked = branches::mark(&path.display().to_string(), &source);
        marked_addons += usize::from(marked != source);
        let mut sandbox = Sandbox::new(64 << 20, 40, 5000);
        let constants =
            platform_constants::source_for(marked.as_bytes(), platform_constants::current());
        let failed = sandbox.load_source(&constants, b"probe");
        assert_eq!(
            failed.map(|error| String::from_utf8_lossy(&error).into_owned()),
            None,
            "{}",
            path.display()
        );
    }

    assert!(marked_addons > 80, "{marked_addons}");
}

fn followed(source: &str) -> (Result<Option<String>, String>, Vec<Passed>, Vec<Site>) {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_following(true);
    let marked = branches::mark("probe", source);
    assert_eq!(marked.lines().count(), source.lines().count());
    let answered = answer(&marked);
    let trail = branches::trail();
    let sites = branches::sites();
    branches::set_following(false);

    (answered, trail, sites)
}

#[test]
fn following_tells_what_happened_in_order() {
    let source = "local fn kind(channel)\n\tif channel.type == 1 then\n\t\treturn 'direct'\n\tend\n\treturn channel.name or 'none'\nend\nreturn kind({ type = 5 })";
    let (answered, trail, sites) = followed(source);
    assert_eq!(answered, Ok(Some("none".to_owned())));
    let told: Vec<_> = trail
        .iter()
        .filter(|passed| !matches!(passed, Passed::Was(..)))
        .map(|passed| match passed {
            Passed::Entered(id) => (sites[*id].line, "entered".to_owned()),
            Passed::Returned(id) => (sites[*id].line, "returned".to_owned()),
            Passed::Went(id, side) => (sites[*id].line, side.to_string()),
            Passed::Was(id, value) => (sites[*id].line, value.clone()),
            Passed::Compared(id, left, right) => (sites[*id].line, format!("{left} {right}")),
        })
        .collect();
    let told: Vec<_> = told
        .iter()
        .map(|(line, what)| (*line, what.as_str()))
        .collect();
    assert_eq!(
        told,
        [
            (1, "entered"),
            (7, "returned"),
            (1, "entered"),
            (2, "5 1"),
            (2, "false"),
            (5, "returned"),
            (5, "false"),
        ]
    );
    let direct = sites
        .iter()
        .find(|site| site.line == 3)
        .expect("the return in the condition");
    let (condition, side) = direct.guard.expect("a condition around it");
    assert_eq!((sites[condition].line, side), (2, true));
}

#[test]
fn following_counts_the_statements_that_started() {
    let source = "local n = 0\nfor i = 1, 3 do n += i end\nlocal fn quiet(x) if x then n = 9 return end n = 7 end\nquiet(false) local m=n==1 m=2\nreturn n";
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    branches::set_following(true);
    let marked = branches::mark("probe", source);
    assert_eq!(answer(&marked), Ok(Some("7".to_owned())));
    let sites = branches::sites();
    let ran: BTreeMap<&str, usize> = branches::stepped()
        .into_iter()
        .map(|(site, runs)| (&source[sites[site].at..sites[site].end], runs))
        .collect();
    branches::set_following(false);

    assert_eq!(ran["n += i"], 3);
    assert_eq!(ran["n = 7"], 1);
    assert_eq!(ran["m=2"], 1);
    assert_eq!(ran["return n"], 1);
    assert!(!ran.contains_key("n = 9"));
}

#[test]
fn followed_code_answers_as_before() {
    for source in [
        "local double = |x| -> x * 2\nreturn double(4)",
        "local both = |a, b| -> a and b\nreturn both(1, 'b')",
        "local fn nothing() end\nreturn nothing() == nil",
        "return (|| -> { 1, 2 })()[2]",
        "local list = { 3, 1, 2 }\ntable.sort(list, fn(a, b) return a < b end)\nreturn list[1]",
        "local n = 0\nfor i = 1, 5 do if i % 2 == 0 then continue end n += i end\nreturn n",
        "local text = 'x'\nif text == 'y' then return 1 elseif text == 'x' then return 2 else return 3 end",
    ] {
        assert_eq!(followed(source).0, answer(source), "{source}");
    }
}

#[test]
fn callbacks_given_to_the_api_are_listed() {
    let source = "local fn on_event(event) end\nlocal paint = |node| -> {}\nlocal key = 'x'\nastral.events.on(astral.Event.Gateway, on_event, { 'READY' })\nastral.ui.patch({ id = 'message.' }, paint)\nastral.storage.get(key)\nastral.time.after(5, fn()\n\tprint('late')\nend)";
    let listed: Vec<_> = handlers(source)
        .into_iter()
        .map(|handler| (handler.line, handler.call, handler.subject))
        .collect();

    let named =
        |line: usize, call: &str, subject: &str| (line, call.to_owned(), subject.to_owned());

    assert_eq!(
        listed,
        [
            named(4, "astral.events.on", "astral.Event.Gateway"),
            named(5, "astral.ui.patch", "{ id = 'message.' }"),
            named(7, "astral.time.after", "5"),
        ]
    );
}

#[test]
fn a_job_from_marked_code_runs_where_nothing_listens() {
    let _one = ONE_HUNT.lock().unwrap_or_else(PoisonError::into_inner);
    let source = "return fn(n) if n > 1 and n < 9 then return { twice = n * 2 } end end";
    branches::set_hunting(true);
    let marked = branches::mark("probe", &astral_lua::origins::mark(source));
    branches::set_hunting(false);
    let mut sandbox = Sandbox::new(8 << 20, 40, 5000);
    assert_eq!(sandbox.load_source(marked.as_bytes(), b"probe"), None);
    assert_eq!(sandbox.call(0, 1), None);
    let job = sandbox.lua().dump(false).unwrap();

    assert_eq!(
        astral_lua::host::worker::run_job("probe", &job, &serde_json::json!(4)),
        Ok(serde_json::json!({ "twice": 8 }))
    );
}
