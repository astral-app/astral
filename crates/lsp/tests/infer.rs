use astral_lsp::infer::{Inference, alone, certain_problems, infer, possible_problems};

fn at(source: &str, found: &Inference, text: &str, nth: usize) -> Option<String> {
    let (offset, _) = source.match_indices(text).nth(nth).expect("the text");
    found.at(offset)
}

fn hints(source: &str) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, String)> = infer(source, &alone)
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
    let found = infer(source, &alone);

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
    let found = infer(source, &alone);

    assert_eq!(
        hints(source),
        [
            (1, ": string".to_owned()),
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
    let found = infer(source, &alone);

    assert_eq!(
        at(source, &found, "timer)", 0),
        Some("timer: integer?".to_owned())
    );
    assert_eq!(
        at(source, &found, "count)", 0),
        Some("count: integer|string".to_owned())
    );
    assert_eq!(certain_problems(source, &alone).len(), 0);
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
        messages(certain_problems(source, &alone)),
        [
            "3: 'user' is always nil here, so reading .id fails",
            "6: 'ready' is always true here, so calling it fails",
        ]
    );
}

#[test]
fn the_text_of_code_points_has_methods() {
    let source = "local text = utf8.char(65)\nprint(text:sub(1, 1))\n";

    assert_eq!(certain_problems(source, &alone).len(), 0);
}

#[test]
fn values_the_sdk_may_leave_out_are_doubted_until_checked() {
    let doubted = "local user = astral.discord.user('1')\nprint(user.id)\nprint(user.username)\n";
    assert_eq!(
        messages(possible_problems(doubted, &alone)),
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
            messages(possible_problems(&source, &alone)),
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
    let found = infer(source, &alone);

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
    let found = infer(source, &alone);

    assert_eq!(
        messages(possible_problems(source, &alone)),
        Vec::<String>::new()
    );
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
    let found = infer(source, &alone);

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
    assert!(certain_problems(source, &alone).is_empty());
    assert!(possible_problems(source, &alone).is_empty());
}

fn mistakes(source: &str) -> Vec<String> {
    messages(certain_problems(source, &alone))
}

#[test]
fn code_that_never_does_what_it_says_is_a_mistake() {
    let source = "local text = 'abc'
local count = #text
print({ a = 1, ['a'] = 2 })
print(astral.id == {})
print(text == 5, count < 'x')
print(text.length, text:lowr(), string.lowr)
if not count == 2 then print(1) end
print(string.format('%d %d', 1), ('%y'):format(1))
print(text:find('[a'), text:match('(a'), text:gsub('a'))
print(regex.new('(a'), regex.new('/a/x'))
if type(astral.id) == 'strings' then print(2) end
if count == 1 or 2 then print(3) end
if count == 1 or count == 2 or (3) or 4 then print(4) end
";

    assert_eq!(
        mistakes(source),
        [
            "3: this table already has 'a', and only the last one stays",
            "4: this is always false, because a new table only equals itself; write next(astral.id) == nil to see whether it is empty",
            "5: this is always false, because it compares text with a number",
            "5: this fails, because it compares a number with text",
            "6: 'text' is text, which has no 'length'; write #text for its length",
            "6: 'text' is text, which has no 'lowr'; did you mean 'lower'?",
            "6: string has no 'lowr'; did you mean 'lower'?",
            "7: 'not' only belongs to 'count' here, so this is always false; write count ~= 2",
            "8: this format needs 2 values, but gets 1",
            "8: this format fails: invalid conversion '%y' to 'format'",
            "9: this pattern fails: malformed pattern (missing ']')",
            "9: this pattern fails: unfinished capture",
            "9: string.gsub needs 3 values, but gets 2",
            "10: this regex fails: unclosed group",
            "10: regex has no flag 'x'",
            "11: type never gives 'strings', so this is always false; did you mean 'string'?",
            "12: this is always true, because 2 on its own counts as true; write or count == 2",
            "13: this is always true, because 4 on its own counts as true; write or count == 4",
        ]
    );
}

#[test]
fn an_id_of_something_else_is_a_mistake() {
    let source = "astral.events.on(astral.Event.MessageCreate, fn(message)
	astral.discord.user(message.channel_id)
	astral.discord.member(message.author_id, message.guild_id)
	astral.discord.user(message.author_id)
	astral.discord.guild(message.guild_id)
	if message.author_id == message.guild_id then print(1) end
	if message.author_id == astral.discord.me() then print(2) end
	local id = message.channel_id
	astral.discord.muted(id)
	astral.discord.nickname(id)
	astral.discord.user('123')
end)
";

    assert_eq!(
        mistakes(source),
        [
            "2: astral.discord.user: 'id' is the ID of a user, but this is the ID of a channel",
            "3: astral.discord.member: 'guild' is the ID of a server, but this is the ID of a user",
            "3: astral.discord.member: 'user' is the ID of a user, but this is the ID of a server",
            "6: this is always false, because it compares the ID of a user with the ID of a server",
            "10: astral.discord.nickname: 'id' is the ID of a user, but this is the ID of a channel",
        ]
    );
}

#[test]
fn code_that_may_be_right_is_no_mistake() {
    let source = "local text = 'abc'
local seen = nil
local later = 'a'
local fn change() later = 5 end
change()
if later == 5 then print(seen) end
for index = 1, 3 do
	if index == 2 then seen = 'x' end
end
if seen == 'x' or later then print(1) end
local shown = text == 'b' or 'none'
local fn is_on(value, other) return not value == other end
print(is_on(true, false), shown, text == nil)
print(string.format('%5.1f%%', 2), string.format('%d %d', change()), text:find('[', 1, true))
print(text:gsub('(%w)%1', '%1'), text:match('^%f[%w][]a]-$'), type(text) == 'userdata')
print({ 1, 2, [3] = 4, a = 1, b = 1 }, select('#', change()))
string.shout = |value| -> value:upper()
local fn is_blocked(relationship: astral.Relationship) return relationship == 'blocked' end
print(is_blocked(astral.Relationship.Friend))
print(string.shout(text), text:shout(), regex.new('/(?<name>a)+/gi'))
";

    assert_eq!(mistakes(source), Vec::<String>::new());
}

#[test]
fn a_list_made_by_a_loop_has_the_type_of_its_values() {
    let source = "local words = { \"a\", \"b\" }\nlocal sizes = [for word in words if word ~= \"a\" -> #word]\nlocal shown = [for i, word in words -> word]\nlocal squares = [for i = 1, 3 -> i * i]\nshown[] = \"last\"\n";
    let shown: Vec<String> = hints(source).into_iter().map(|(_, hint)| hint).collect();

    assert_eq!(
        shown,
        [
            ": integer[]",
            ": string",
            ": integer",
            ": string",
            ": string[]",
            ": integer",
            ": integer[]"
        ]
    );
}

#[test]
fn lists_choices_and_named_types_are_understood() {
    let source = "type Id = string | integer\ntype Ids = Id[]\nrecord User { id: Id, tags: string[], state: \"on\" | \"off\" }\nlocal user, problem = User(astral.thing)\nlocal ids = Ids(astral.thing)\nlocal function f(users: User[], other: any)\n\tlocal first = users[1]\n\tlocal state = first.state\n\tlocal tags = first.tags\n\tif other is User[] then\n\t\tlocal same = other\n\tend\nend\n";

    assert_eq!(
        hints(source),
        [
            (4, ": User?".to_owned()),
            (4, ": string?".to_owned()),
            (5, ": (string|integer)[]?".to_owned()),
            (7, ": User?".to_owned()),
            (8, ": string".to_owned()),
            (9, ": string[]".to_owned()),
            (11, ": User[]".to_owned()),
        ]
    );
}

fn label_of(source: &str, name: &str) -> Option<String> {
    infer(source, &alone)
        .seen
        .iter()
        .rev()
        .find(|seen| seen.name == name)
        .and_then(|seen| seen.value.label())
}

#[test]
fn library_functions_give_back_what_they_get() {
    let given = "local list = { 1, 2 }
local by = { a = true }
";

    for (call, wanted) in [
        ("table.remove(list)", "integer?"),
        ("list:remove()", "integer?"),
        ("next(list)", "integer?"),
        ("table.sorted(list)", "integer[]"),
        ("select('#', 1, 2)", "integer"),
        ("list:find(fn(one) return one > 1 end)", "integer?"),
        ("table.remove(missing)", "nothing known"),
    ] {
        let source = format!("{given}local found = {call}\n");
        assert_eq!(
            label_of(&source, "found")
                .as_deref()
                .unwrap_or("nothing known"),
            wanted,
            "{call}"
        );
    }

    let source = format!("{given}local first, second, third = table.unpack(list)\n");
    assert_eq!(label_of(&source, "third").as_deref(), Some("integer?"));
}

#[test]
fn a_function_gives_each_call_what_it_got() {
    let source = "local fn id(value) return value end
local number, text = id(5), id('a')
";
    assert_eq!(label_of(source, "number").as_deref(), Some("integer"));
    assert_eq!(label_of(source, "text").as_deref(), Some("string"));
}

#[test]
fn a_local_function_knows_what_its_calls_give() {
    let source = "local fn show(name, size) print(name, size) end
show('a')
show('b', 5)
";
    assert_eq!(label_of(source, "name").as_deref(), Some("string"));
    assert_eq!(label_of(source, "size").as_deref(), Some("integer?"));

    let passed_on = format!("{source}astral.events.on('MESSAGE_CREATE', show)\n");
    assert_eq!(label_of(&passed_on, "size"), None);
}

#[test]
fn tables_know_what_the_code_puts_into_them() {
    for (filled, wanted) in [
        ("made[#made + 1] = 'a'", "string[]"),
        ("made[] = 'a'", "string[]"),
        ("table.insert(made, 'a')", "string[]"),
        ("table.insert(made, 1, 'a')", "string[]"),
        ("made['a' .. 1] = 5", "table<string, integer>"),
        ("made[1] = 'a' made[2] = nil", "string[]"),
        ("made[1] = 'a' missing(made)", "table"),
        ("made[1] = 'a' local other = made", "table"),
        ("made[1] = 'a' made = {}", "table"),
    ] {
        let source = format!("local made = {{}}\n{filled}\nprint(made)\n");
        assert_eq!(
            label_of(&source, "made").as_deref(),
            Some(wanted),
            "{filled}"
        );
    }
}

#[test]
fn a_parameter_is_not_doubted_for_what_its_calls_give() {
    let source = "local fn shout(user)
	return has_name(user) and user.global_name:upper()
end
local user = astral.discord.user('1')
if user then print(shout(user)) end
";
    assert!(infer(source, &alone).possible.is_empty());
}

#[test]
fn loops_know_what_their_function_gives() {
    for (walked, wanted) in [
        ("('a b'):gmatch('%a')", Some("string")),
        ("('a b'):gmatch('()%a')", None),
        ("made()", Some("number")),
        ("listed()", Some("integer")),
        ("missing()", None),
    ] {
        let source = format!(
            "local fn made() return fn() return math.random(1, 2) end end
local fn listed() return {{ 'a' }} end
for item in {walked} do print(item) end\n"
        );
        assert_eq!(label_of(&source, "item").as_deref(), wanted, "{walked}");
    }
}

#[test]
fn parameters_in_braces_take_the_types_of_their_fields() {
    let source = "record Point { x: number, label: string }
local fn show({ x, name = label }: Point, count: integer)
	print(x, name, count)
end
local shown = |{ x }: Point, [first]| -> x
";
    let found = infer(source, &alone);

    assert_eq!(
        at(source, &found, "x, name, count", 0).as_deref(),
        Some("x: number")
    );
    assert_eq!(
        at(source, &found, "name, count", 0).as_deref(),
        Some("name: string")
    );
    assert_eq!(
        at(source, &found, "count)\nend", 0).as_deref(),
        Some("count: integer")
    );
}
