use astral_lint::format::format;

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
