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
