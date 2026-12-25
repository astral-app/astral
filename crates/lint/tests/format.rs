use astral_lint::format::{format, indent_after, indent_of};

#[test]
fn a_defer_block_is_indented_like_any_other() {
    let source = "local fn save()\n\tdefer\n\t\tclose()\n\tend\n\tif on then\n\t\tdefer print(1) end\n\tend\n\tlocal v = try load(1)\n\treturn v\nend\n\nlocal defer = 1\nprint(defer)\ndefer = 2\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);
}

#[test]
fn the_arms_of_a_match_line_up_with_it() {
    let source = "local fn show(event)\n\tmatch event do\n\tcase { author = { bot = true }, name } if #name > 1 then\n\t\tprint(name)\n\tcase {\n\t\tkind = 1,\n\t\tcontent is string,\n\t} then\n\t\tprint(content)\n\tcase _ then\n\t\tif on then\n\t\t\tprint(1)\n\t\tend\n\tend\n\treturn event\nend\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);
}

#[test]
fn arms_on_one_line_leave_the_lines_after_them_alone() {
    let source = "local fn pick(a)\n\tmatch a do case { x = y } then return y case _ then return 1 end\nend\n\nmatch a do case 1 then\n\tf()\ncase 2, 3 then g()\ncase b:kind() if on ? c : d then h() end\n\nswitch a do case 1: f() case 2: if on then g() end end\nmatch a do\ncase 1 then\n\tf()\nend\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);

    let kept = "switch a do\n\tcase 1: if on then f() end\n\tcase 2: g()\nend\n\nmatch a do\ncase 1,\n2 then\n\tf()\nend\n";

    assert_eq!(format(kept), kept);
}

#[test]
fn a_block_after_a_call_is_indented_like_any_other() {
    let source = "after(500) do\n\tlist(\n\t\t1\n\t) do\n\t\tprint(1)\n\tend\n\tlocal p = Point {\n\t\t..old,\n\t\tx = 1,\n\t}\nend\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);
}

#[test]
fn a_function_may_be_called_continue() {
    let source = "local token = astral.background.continue(\"Upload\", fn(kind, held)\n\tprint(kind, held)\nend)\n\nfor index = 1, 2 do\n\tcontinue\nend\n";

    assert_eq!(format(source), source);
}

#[test]
fn the_else_of_a_local_opens_its_own_block() {
    let source = "local fn greet(id)\n\tlocal user = find(id) else return \"nobody\" end\n\tlocal name = pick({\n\t\tuser,\n\t}) else\n\t\tlog(id)\n\t\treturn \"no name\"\n\tend\n\n\tif user.bot then\n\t\tlocal owner = find(user.owner) else return \"nobody's\" end\n\t\treturn owner.name\n\tend\n\n\treturn name\nend\n";

    assert_eq!(format(source), source);
    assert_eq!(format(&source.replace('\t', "")), source);

    let kept =
        "if on then local a = 1 else return end\n\nif on then\n\tlocal a = 1 else\n\treturn\nend\n";

    assert_eq!(format(kept), kept);
}

#[test]
fn both_keywords_for_functions_can_stand_in_one_file() {
    assert_eq!(
        format("local a = fn() return 1 end\nlocal b = function() return 2 end\n"),
        "local a = fn() return 1 end\nlocal b = fn() return 2 end\n"
    );
    assert_eq!(
        format("local fn = print\nfn(1)\nlocal b = function() return 2 end\n"),
        "local func = print\nfunc(1)\nlocal b = fn() return 2 end\n"
    );
}

fn settles(source: &str, expected: &str) {
    assert_eq!(format(source), expected);
    assert_eq!(format(expected), expected);
}

#[test]
fn tokens_get_the_usual_space_between_them() {
    settles(
        "local a,b=1,-2\nlocal t={a=1,[b]=2,title=}\nlocal p=P{..t,x=1}\nprint( a+b,#t , not a )\n",
        "local a, b = 1, -2\nlocal t = { a = 1, [b] = 2, title= }\nlocal p = P{ ..t, x = 1 }\nprint(a + b, #t, not a)\n",
    );
    settles(
        "local fn go (a:number,b=2):string\n\treturn a>b?a:b\nend\n",
        "local fn go(a: number, b = 2): string\n\treturn a > b ? a : b\nend\n",
    );
    settles(
        "x.y : z(1)[ 2 ] =a..b\nx+=1 ; y=- -1\nlocal c = {}\n",
        "x.y:z(1)[2] = a .. b\nx += 1; y = - -1\nlocal c = {}\n",
    );
}

#[test]
fn strings_and_comments_stay_as_they_are() {
    let source = "local a = \"x=1,y\" -- a=b\nlocal b = [[\n  c=d  \n\n\n\n  e]]\nlocal c = 1   -- aligned\nlocal d = $\"{a  ..b} e=f\"\nlocal e = t[ [[k]] ]\nlocal f = \"one\\\n  two\"\n";

    settles(source, source);
}

#[test]
fn a_long_call_is_broken_at_its_arguments() {
    settles(
        "send(\"a message that is quite long already\", \"and another one that is about as long\", channel_id, 100)\n",
        "send(\n\t\"a message that is quite long already\",\n\t\"and another one that is about as long\",\n\tchannel_id,\n\t100\n)\n",
    );
    settles(
        "astral.settings.switch(\"somethingWithALongName\", t(\"SOMETHING\"), true, { subtitle = t(\"SOMETHING_MORE\") })\n",
        "astral.settings.switch(\"somethingWithALongName\", t(\"SOMETHING\"), true, {\n\tsubtitle = t(\"SOMETHING_MORE\"),\n})\n",
    );
    settles(
        "astral.commands.register(\"something_with_a_long_name\", fn(event, options) print(event) return options.first end)\n",
        "astral.commands.register(\"something_with_a_long_name\", fn(event, options)\n\tprint(event)\n\treturn options.first\nend)\n",
    );
}

#[test]
fn a_long_condition_is_broken_at_its_operators() {
    settles(
        "if message.author.id == current_user_id and message.channel_id == open_channel_id or is_forced_open then\n\tgo()\nend\n",
        "if message.author.id == current_user_id\n\tand message.channel_id == open_channel_id\n\tor is_forced_open\nthen\n\tgo()\nend\n",
    );
    settles(
        "local text = \"a text that is long enough to need \" .. first_part_of_it .. \" another line, \" .. second_part\n",
        "local text = \"a text that is long enough to need \" .. first_part_of_it .. \" another line, \"\n\t.. second_part\n",
    );
}

#[test]
fn comments_keep_their_place_in_a_broken_table() {
    settles(
        "local t = { first = \"something that is long\", -- about the first\n\tsecond = \"something\", third = { 1, 2, 3 }, fourth = \"something that is very long indeed, really\" }\n",
        "local t = { first = \"something that is long\", -- about the first\n\tsecond = \"something\",\n\tthird = { 1, 2, 3 },\n\tfourth = \"something that is very long indeed, really\",\n}\n",
    );
}

#[test]
fn the_code_of_a_switch_case_stands_deeper_than_the_case() {
    let source = "switch kind do\n\tcase 1:\n\t\tgo()\n\t\tif on then\n\t\t\tstop()\n\t\tend\n\n\t\tbreak\n\tcase 2, 3: stop()\n\tdefault:\n\t\tswitch other do\n\t\t\tcase 4:\n\t\t\t\tgo()\n\t\tend\nend\n";

    settles(source, source);
    assert_eq!(format(&source.replace('\t', "")), source);
    assert_eq!(indent_after("switch kind do\n\tcase 1:\n"), "\t\t");
    assert_eq!(
        indent_of("switch kind do\n\tcase 1:\n\t\tgo()", "case 2:"),
        "\t"
    );
}

#[test]
fn unfinished_code_is_only_indented() {
    assert_eq!(
        format("if a then\nlocal b=1\nprint(b+\n"),
        "if a then\n\tlocal b=1\n\tprint(b+\n"
    );
}

#[test]
fn rows_of_short_values_are_only_broken_where_they_are_full() {
    let numbers = |count: usize| vec!["1000"; count].join(", ");

    settles(
        &format!("local t = {{\n\t{},\n}}\n", numbers(20)),
        &format!("local t = {{\n\t{},\n\t{},\n}}\n", numbers(16), numbers(4)),
    );
}

#[test]
fn parameters_can_unpack_a_table() {
    let source = "local fn show({ name, who = author }: Message, [first, second] = {}, wait = 5m)\n\treturn |{ id }| -> id + wait\nend\n";

    assert_eq!(format(source), source);
}
