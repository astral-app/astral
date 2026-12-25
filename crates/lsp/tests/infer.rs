use astral_lsp::infer::{Inference, certain_problems, infer, possible_problems};

fn at(source: &str, found: &Inference, text: &str, nth: usize) -> Option<String> {
    let (offset, _) = source.match_indices(text).nth(nth).expect("the text");
    found.at(offset)
}

fn hints(source: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = infer(source)
        .hints
        .into_iter()
        .map(|hint| {
            let line = source[..hint.offset].matches('\n').count() + 1;
            (line, hint.label)
        })
        .collect();
    found.sort();
    found
}

fn messages(problems: Vec<astral_lint::lint::Problem>) -> Vec<String> {
    problems
        .into_iter()
        .map(|problem| format!("{}: {}", problem.line, problem.message))
        .collect()
}

#[test]
fn checks_narrow_a_local_and_its_fields() {
    let source = "local user = astral.discord.user('1')
if user then
	print(user, user.global_name)
	if user.global_name then
		print(user.global_name)
	end
else
	print(user)
end
print(user)
";
    let found = infer(source);

    assert_eq!(
        at(source, &found, "user =", 0),
        Some("user: astral.User?".into())
    );
    assert_eq!(
        at(source, &found, "user, ", 0),
        Some("user: astral.User".into())
    );
    assert_eq!(
        at(source, &found, "global_name", 0),
        Some("global_name: string?".into())
    );
    assert_eq!(
        at(source, &found, "global_name", 2),
        Some("global_name: string".into())
    );
    assert_eq!(at(source, &found, "user)\n", 0), Some("user: nil".into()));
    assert_eq!(
        at(source, &found, "user)\n", 1),
        Some("user: astral.User?".into())
    );
}

#[test]
fn returns_fields_and_callback_parameters_are_worked_out() {
    let source = "local fn name_of(id)
	local user = astral.discord.user(id)
	if not user then
		return nil
	end
	return user.global_name or user.username
end
local app = { count = 0 }
app.last = name_of('1')
print(app.last, app.count)
astral.ui.patch({ id = 'x' }, fn(node)
	return { text = node.text }
end)
for index, language in astral.i18n.languages do
	print(index, language)
end
";
    let found = infer(source);

    assert_eq!(
        hints(source),
        [
            (1, ": string?".to_owned()),
            (2, ": astral.User?".to_owned()),
            (11, ": astral.PatchTarget".to_owned()),
            (11, ": { text: string? }".to_owned()),
            (14, ": integer".to_owned()),
            (14, ": string".to_owned()),
        ]
    );
    assert_eq!(
        at(source, &found, "last", 1),
        Some("last: string?".to_owned())
    );
    assert_eq!(
        at(source, &found, "count", 1),
        Some("count: integer".to_owned())
    );
}

#[test]
fn a_local_that_changes_has_every_type_it_is_given() {
    let source = "local timer = nil
local fn stop()
	print(timer)
	timer.x = 1
end
timer = astral.time.after(5, stop)
local count = 0
for _ = 1, 3 do
	print(count)
	count = count .. 'x'
end
";
    let found = infer(source);

    assert_eq!(
        at(source, &found, "timer)", 0),
        Some("timer: integer?".to_owned())
    );
    assert_eq!(
        at(source, &found, "count)", 0),
        Some("count: integer|string".to_owned())
    );
    assert_eq!(certain_problems(source).len(), 0);
}

#[test]
fn only_what_must_fail_is_a_warning() {
    let source = "local user = astral.discord.user('1')
if not user then
	print(user.id)
end
local ready = true
ready()
local later
local fn use()
	return later.id
end
later = astral.discord.user('2')
";

    assert_eq!(
        messages(certain_problems(source)),
        [
            "3: 'user' is always nil here, so reading .id fails",
            "6: 'ready' is always true here, so calling it fails",
        ]
    );
}

#[test]
fn the_text_of_code_points_has_methods() {
    let source = "local text = utf8.char(65)\nprint(text:sub(1, 1))\n";

    assert_eq!(certain_problems(source).len(), 0);
}

#[test]
fn values_the_sdk_may_leave_out_are_doubted_until_checked() {
    let doubted = "local user = astral.discord.user('1')\nprint(user.id)\nprint(user.username)\n";
    assert_eq!(
        messages(possible_problems(doubted)),
        ["2: 'user' may be nil, as astral.discord.user can be; check it first, or use ?."]
    );

    for checked in [
        "if not user then return end\nprint(user.id)",
        "print(user and user.id)",
        "print(user?.id)",
        "assert(user)\nprint(user.id)",
        "if not user or user.id == '2' then return end\nprint(user.id)",
        "if type(user) == 'table' then print(user.id) end",
        "local known = user ~= nil and user.id == '2'\nif known then print(user.id) end",
        "if user?.id == '2' then print(user.username) end",
        "while true do\nif user == nil then break end\nprint(user.id)\nend",
    ] {
        let source = format!("local user = astral.discord.user('1')\n{checked}\n");
        assert_eq!(
            messages(possible_problems(&source)),
            Vec::<String>::new(),
            "{checked}"
        );
    }
}

#[test]
fn a_match_gives_its_names_the_types_of_the_fields() {
    let source = "local user = astral.discord.user('1')
match user do
case { global_name } then
	print(global_name)
case { id is number }, { username } then
	print(id, username)
case _ then
	return
end
if user is table then
	print(user)
end
";
    let found = infer(source);

    assert_eq!(
        at(source, &found, "global_name)", 0),
        Some("global_name: string".into())
    );
    assert_eq!(at(source, &found, "id, ", 0), Some("id: number?".into()));
    assert_eq!(
        at(source, &found, "username)", 0),
        Some("username: string?".into())
    );
    assert_eq!(
        at(source, &found, "user)\n", 0),
        Some("user: astral.User".into())
    );
}

#[test]
fn a_missing_value_skips_the_rest_of_its_chain() {
    let source = "local user = astral.discord.user('1')
local name = user?.id:upper()
local size = #(user?.id:rep(2) ?? '')
local tail = user?.id:sub(1):lower()
print(name, size, tail)
user?.id:rep(3)
print(user)
";
    let found = infer(source);

    assert_eq!(messages(possible_problems(source)), Vec::<String>::new());
    assert_eq!(
        at(source, &found, "tail =", 0),
        Some("tail: string?".into())
    );
    assert_eq!(
        at(source, &found, "user)\n", 0),
        Some("user: astral.User?".into())
    );
}

#[test]
fn a_local_has_a_value_after_its_else() {
    let source = "local fn name_of(id)
	local user = astral.discord.user(id) else return nil end
	return user.username
end
local { username, tag = id } = astral.discord.user('1')
local card = { username= }
print(name_of('1'), tag, card)
";
    let found = infer(source);

    assert_eq!(
        at(source, &found, "user.username", 0),
        Some("user: astral.User".into())
    );
    assert_eq!(
        at(source, &found, "username= }", 0),
        at(source, &found, "username, tag", 0)
    );
}

#[test]
fn an_unfinished_line_only_loses_its_own_types() {
    let source = "local name = \"a\"\nlocal broken = name +\nlocal size = #name\nlocal fn shout()\n\treturn name .. size\nend\n";

    assert_eq!(
        hints(source),
        [(3, ": integer".to_owned()), (4, ": string".to_owned()),]
    );
}

#[test]
fn newer_syntax_keeps_its_types() {
    let source = "local four = 2\nfour++\nlocal low = if four > 2 then \"a\" else \"b\" end\nlocal name = switch four do\n\tcase -1 -> \"less\"\n\tdefault -> \"more\"\nend\nlocal is_listed = four in { 1, 2 }\nif found := name then\n\tlocal shown = found\nend\n";

    assert_eq!(
        hints(source),
        [
            (3, ": string".to_owned()),
            (4, ": string".to_owned()),
            (8, ": boolean".to_owned()),
            (9, ": string".to_owned()),
            (10, ": string".to_owned()),
        ]
    );
}

#[test]
fn built_in_functions_tell_what_they_return() {
    let source = "local text = 'a b'
local first = text:find('b')
local short = text:strip()
local starts = text:startswith('a')
local parts = text:split(' ')
local whole = math.tointeger('3')
local wide = math.pi
local seconds = os.time()
local before, after = text:match('(%w) (%w)')
print(after.size)
";

    assert_eq!(
        hints(source),
        [
            (2, ": integer?".to_owned()),
            (3, ": string".to_owned()),
            (4, ": boolean".to_owned()),
            (5, ": string[]".to_owned()),
            (6, ": integer?".to_owned()),
            (7, ": number".to_owned()),
            (9, ": string?".to_owned()),
        ]
    );
    assert!(certain_problems(source).is_empty());
    assert!(possible_problems(source).is_empty());
}
