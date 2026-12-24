use astral_pluto_vm::{Kind, Value, Vm};

use super::Choices;
use super::pattern::{Captured, every, find, find_text, replace};

const SCRIPT: &[u8] = br#"
return function(text, pattern, template, from, most)
	local all = {}
	local has_all = pcall(function()
		for a, b, c, d in text:gmatch(pattern) do
			all[#all + 1] = table.pack(a, b, c, d)
		end
	end)
	return table.pack(pcall(string.find, text, pattern, from)),
		table.pack(pcall(string.gsub, text, pattern, template, most)),
		has_all,
		all,
		table.pack(pcall(string.match, text, pattern, from))
end
"#;

const LETTERS: &[u8] = b"aabbAc1 .-(%)]^$\n_\xe9";

const PIECES: [&[u8]; 30] = [
    b"a", b"b", b".", b"%a", b"%A", b"%d", b"%s", b"%S", b"%w", b"%W", b"%p", b"%x", b"%u", b"%l",
    b"[ab]", b"[^ab]", b"[a-c]", b"[%w_]", b"[]]", b"[^%s-]", b"%%", b"%.", b"(", b")", b"()",
    b"$", b"^", b"%f[%w]", b"%b()", b"%1",
];

const SUFFIXES: [&[u8]; 8] = [b"", b"", b"", b"", b"+", b"*", b"-", b"?"];
const TEMPLATES: [&[u8]; 8] = [b"", b"x", b"<%0>", b"%1", b"%2%1", b"%%", b"%", b"%z"];
const LONGEST_TEXT: usize = 14;
const MOST_PIECES: usize = 7;
const SHOWN_CAPTURES: usize = 4;

fn captured(value: &Value) -> Option<Captured> {
    match value.kind() {
        Kind::Str(text) => Some(Captured::Text(text.to_vec())),
        Kind::Int(position) => Some(Captured::Position(position as usize)),
        _ => None,
    }
}

fn unpacked(value: &Value) -> Vec<Option<Captured>> {
    let table = value.table().expect("a packed list");
    let table = table.borrow();

    let Kind::Int(count) = table.get_str("n").kind() else {
        panic!("a packed list has its length");
    };

    (1..=count)
        .map(|index| captured(&table.get_int(index)))
        .collect()
}

fn outcome(value: &Value) -> Option<Vec<Option<Captured>>> {
    let is_fine = value.table().expect("a packed list").borrow().get_int(1);

    is_fine.truthy().then(|| unpacked(value).split_off(1))
}

fn some(captures: Vec<Captured>) -> Vec<Option<Captured>> {
    captures.into_iter().map(Some).collect()
}

/// Looks for the same pattern with the VM and with the plain matcher.
pub fn check(data: &[u8]) {
    let mut choices = Choices::new(data);
    let text: Vec<u8> = (0..choices.below(LONGEST_TEXT + 1))
        .map(|_| *choices.pick(LETTERS))
        .collect();
    let mut pattern = Vec::new();

    for _ in 0..choices.below(MOST_PIECES + 1) {
        pattern.extend_from_slice(choices.pick(&PIECES));
        pattern.extend_from_slice(choices.pick(&SUFFIXES));
    }

    let template = *choices.pick(&TEMPLATES);
    let from = choices.below(text.len() + 1);
    let most = choices.below(6);
    let shown = format!(
        "text {:?}, pattern {:?}, template {:?}, from {}, most {most}",
        String::from_utf8_lossy(&text),
        String::from_utf8_lossy(&pattern),
        String::from_utf8_lossy(template),
        from + 1
    );

    let mut vm = Vm::new();
    let run = vm.run(SCRIPT, "=text").ok().expect("the script loads");
    let results = vm
        .call(
            run[0].clone(),
            vec![
                Value::bytes(&text),
                Value::bytes(&pattern),
                Value::bytes(template),
                Value::Int(from as i64 + 1),
                Value::Int(most as i64),
            ],
        )
        .ok()
        .expect("the script runs");

    assert_eq!(
        outcome(&results[0]),
        find_text(&text, &pattern, from)
            .ok()
            .map(|found| found.map_or_else(|| vec![None], some)),
        "string.find: {shown}"
    );

    let matched = find(&text, &pattern, from).ok().map(|found| {
        found.map_or_else(
            || vec![None],
            |found| match found.as_slice() {
                [Captured::Position(start), Captured::Position(end)] => {
                    vec![Some(Captured::Text(text[start - 1..*end].to_vec()))]
                }
                _ => some(found[2..].to_vec()),
            },
        )
    });
    assert_eq!(outcome(&results[4]), matched, "string.match: {shown}");

    let replaced = replace(&text, &pattern, template, most)
        .ok()
        .map(|(text, count)| some(vec![Captured::Text(text), Captured::Position(count)]));
    assert_eq!(outcome(&results[1]), replaced, "string.gsub: {shown}");

    let expected = every(&text, &pattern).ok();
    assert_eq!(
        results[2].truthy(),
        expected.is_some(),
        "string.gmatch fails: {shown}"
    );

    if let Some(expected) = expected {
        let list = results[3].table().expect("a list").clone();
        let list = list.borrow();
        let all: Vec<_> = (1..=list.length())
            .map(|index| unpacked(&list.get_int(index)))
            .collect();
        let expected: Vec<_> = expected
            .into_iter()
            .map(|captures| {
                let mut shown = some(captures);
                shown.resize(SHOWN_CAPTURES, None);
                shown
            })
            .collect();
        assert_eq!(all, expected, "string.gmatch: {shown}");
    }
}
