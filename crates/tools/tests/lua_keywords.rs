use astral_tools::lua_keywords::{fix, long_keywords};

#[test]
fn flags_the_long_keyword_outside_strings_and_comments() {
    let source = "local fn a() end\nlocal b = function() end\nlocal kind = \"function\"\nlocal text = $\"{type(x) == 'function'}\"\nlocal long = [[function]]\nt.function = 1\n";
    let lines: Vec<usize> = long_keywords(source)
        .into_iter()
        .map(|word| word.line)
        .collect();
    assert_eq!(lines, vec![2]);
}

#[test]
fn fix_rewrites_keywords_and_renames_fn_identifiers() {
    let source = "local function run(fn)\n\treturn { fn = fn, call = function() return fn() end }, t.fn, a .. fn\nend\nlocal kind = type(run) == \"function\"\n";
    let expected = "local fn run(func)\n\treturn { fn = func, call = fn() return func() end }, t.fn, a .. func\nend\nlocal kind = type(run) == \"function\"\n";
    assert_eq!(fix(source), expected);
}

#[test]
fn fix_leaves_interpolated_text_alone_but_rewrites_its_code() {
    let source = "local text = $\"function {(function() return 1 end)()}\"\n";
    assert_eq!(
        fix(source),
        "local text = $\"function {(fn() return 1 end)()}\"\n"
    );
}

#[test]
fn fix_leaves_converted_files_alone() {
    let source =
        "local fn run(func)\n\treturn fn() return func() end\nend\nastral.on_stop = fn() end\n";
    assert_eq!(astral_tools::lua_keywords::fix(source), source);
    let once = astral_tools::lua_keywords::fix("local function a(fn) return fn end\n");
    assert_eq!(astral_tools::lua_keywords::fix(&once), once);
}

#[test]
fn fix_keeps_the_short_keyword_in_files_that_mix_both() {
    let source = "local fn split(text)\n\treturn text\nend\nfunction M.parse(text)\n\treturn split(text)\nend\n";
    let expected =
        "local fn split(text)\n\treturn text\nend\nfn M.parse(text)\n\treturn split(text)\nend\n";
    assert_eq!(fix(source), expected);
}
