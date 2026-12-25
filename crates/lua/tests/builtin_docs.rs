use std::collections::BTreeSet;

use astral_lua::api::Mode;
use astral_lua::sandbox::Sandbox;

const LIBRARY: &str = include_str!("../../../packages/sdk/library/pluto.lua");

const LIBRARIES: [&str; 5] = ["string", "table", "math", "utf8", "coroutine"];

const GIVEN_BY_THE_HOST: [&str; 1] = ["require"];

const NAMES: &[u8] = b"local names = {}
for name, value in pairs(_G) do
    if type(value) == 'function' then names[#names + 1] = name end
end
for _, library in ipairs({ 'string', 'table', 'math', 'utf8', 'coroutine' }) do
    for name in pairs(_G[library]) do names[#names + 1] = library .. '.' .. name end
end
return table.concat(names, ' ')";

fn existing() -> BTreeSet<String> {
    let mut sandbox = Sandbox::new(8 << 20, 1000, 5000);
    assert!(sandbox.load(NAMES, b"names", Mode::Text).is_none());
    assert!(sandbox.call(0, 1).is_none());

    sandbox
        .lua()
        .text(-1)
        .unwrap_or_default()
        .split(' ')
        .map(str::to_owned)
        .collect()
}

fn described() -> BTreeSet<String> {
    let mut described = false;
    let mut found = BTreeSet::new();

    for line in LIBRARY.lines() {
        if let Some(note) = line.strip_prefix("---") {
            described |= !note.starts_with('@');
            continue;
        }

        let name = line
            .strip_prefix("function ")
            .and_then(|rest| rest.split('(').next())
            .or_else(|| line.split_once(" = ").map(|(name, _)| name));

        if let Some(name) = name {
            assert!(described, "{name} has no description");
            found.insert(name.to_owned());
        }

        described = false;
    }

    found
}

#[test]
fn every_built_in_function_is_described_and_every_description_has_a_function() {
    let mut wanted = existing();
    wanted.extend(LIBRARIES.map(str::to_owned));
    wanted.extend(GIVEN_BY_THE_HOST.map(str::to_owned));

    assert_eq!(described(), wanted);
}

/// How many values each function is described to need, for the check that finds calls with fewer.
fn needed_values() -> Vec<(String, usize)> {
    let mut optional = BTreeSet::new();
    let mut found = Vec::new();

    for line in LIBRARY.lines() {
        if let Some(parameter) = line.strip_prefix("---@param ") {
            let (name, kind) = parameter.split_once(' ').unwrap_or_default();

            if name.ends_with('?') || kind.contains("|nil") {
                optional.insert(name.trim_end_matches('?'));
            }

            continue;
        }

        if let Some((name, listed)) = line
            .strip_prefix("function ")
            .and_then(|rest| rest.split_once('('))
        {
            let names: Vec<&str> = listed
                .split(')')
                .next()
                .unwrap_or_default()
                .split(", ")
                .collect();
            let last = names
                .iter()
                .rposition(|name| !name.is_empty() && *name != "..." && !optional.contains(name));
            found.push((name.to_owned(), last.map_or(0, |last| last + 1)));
        }

        if !line.starts_with("---") {
            optional.clear();
        }
    }

    found
}

#[test]
fn a_built_in_function_fails_without_the_values_it_is_described_to_need() {
    let mut works = Vec::new();

    for (name, needed) in needed_values() {
        if needed == 0 || GIVEN_BY_THE_HOST.contains(&name.as_str()) {
            continue;
        }

        let source = format!(
            "local kinds = {{ 'a', 1, {{ 'a', 'b' }}, fn() end, coroutine.create(fn() end) }}
local fn works(given, count)
    if count == 0 then return (pcall({name}, table.unpack(given))) end
    for _, value in ipairs(kinds) do
        given[count] = value
        if works(given, count - 1) then return true end
    end
    return false
end
return works({{}}, {}) and 'works' or ''",
            needed - 1
        );
        let mut sandbox = Sandbox::new(8 << 20, 1_000_000, 5_000_000);
        assert!(
            sandbox
                .load(source.as_bytes(), b"needed", Mode::Text)
                .is_none(),
            "{name}"
        );

        if sandbox.call(0, 1).is_none() && sandbox.lua().text(-1).as_deref() == Some("works") {
            works.push(name);
        }
    }

    assert_eq!(works, Vec::<String>::new());
}
