use astral_lua::api::Mode;
use astral_lua::fn_keyword::desugar;
use astral_lua::handle::OwnedLua;

fn desugared(source: &str) -> String {
    String::from_utf8(desugar(source.as_bytes()).into_owned()).unwrap()
}

#[test]
fn fn_becomes_function_and_lines_stay_put() {
    assert_eq!(
        desugared("local fn greet()\n\treturn fn(x) return x end\nend"),
        "local function greet()\n\treturn function(x) return x end\nend"
    );
}

#[test]
fn strings_comments_and_longer_names_are_left_alone() {
    let source = "local fname = \"fn\" -- fn\nlocal long = [[fn]]\nprint(fname, long, fnx)";
    assert_eq!(desugared(source), source);
}

#[test]
fn fn_inside_interpolation_is_desugared() {
    assert_eq!(
        desugared("print($\"{(fn() return 1 end)()}\")"),
        "print($\"{(function() return 1 end)()}\")"
    );
}

#[test]
fn bytecode_passes_through_untouched() {
    let bytecode = b"\x1bLua fn";
    assert!(matches!(desugar(bytecode), std::borrow::Cow::Borrowed(_)));
}

#[test]
fn a_zero_byte_in_text_is_left_alone() {
    for source in ["$\"\0", "$\"\0\" .. \"\0fn\"", "\"\0 fn\""] {
        assert_eq!(desugared(source), source);
    }

    assert_eq!(desugared("$'\0' fn"), "$'\0' function");
}

fn load_error(source: &str) -> String {
    let mut lua = OwnedLua::new();
    assert!(!lua.load(source.as_bytes(), "=main.lua", Mode::Text));

    lua.text(-1).unwrap()
}

#[test]
fn load_errors_point_at_the_original_source() {
    assert_eq!(
        load_error("local value = fn(a) return a + end\n"),
        "main.lua:1: unexpected symbol near 'end'\n    1 | local value = fn(a) return a + end\n      |                                ^^^ here: unexpected symbol."
    );
}

#[test]
fn errors_at_fn_name_the_keyword_as_written() {
    let message = astral_lua::fn_keyword::restore_message(
        "main.lua:1: unexpected symbol near 'function'\n    1 | x = 1 function\n      |       ^^^^^^^^ here: unexpected symbol.",
        b"x = 1 fn",
    );
    assert_eq!(
        message,
        "main.lua:1: unexpected symbol near 'fn'\n    1 | x = 1 fn\n      |       ^^ here: unexpected symbol."
    );
}

#[test]
fn warnings_mark_names_where_they_stand_in_the_original_source() {
    let source = "local f = fn(a) return fn() return prnt(a) end end\nif astral.platform == 'ios' then f(usr) end\n";
    let found: Vec<(i32, &str)> = astral_lua::compiler::editor_warnings(source, false)
        .into_iter()
        .map(|warning| {
            let [start, end] = warning.name.unwrap();
            (warning.line, &source[start..end])
        })
        .collect();

    assert_eq!(found, [(1, "prnt"), (2, "usr")]);
}

#[test]
fn a_choice_without_its_enum_becomes_its_value() {
    assert_eq!(
        desugared(
            "local row = { type = .Text, style = .Italic } -- .Text\nf(.View, row.Text, a or .Center)"
        ),
        "local row = { type = \"text\", style = 2 } -- .Text\nf(\"view\", row.Text, a or \"center\")"
    );
    assert_eq!(
        desugared(
            "local x = on ? .Center : .Start\nmatch x\ncase .Center then f() end\nlocal a = b\n.Text"
        ),
        "local x = on ? \"center\" : \"start\"\nmatch x\ncase \"center\" then f() end\nlocal a = b\n.Text"
    );
    assert_eq!(
        desugared("return $\"{f(.Text)}\" .. .5"),
        "return $\"{f(\"text\")}\" .. .5"
    );
}

#[test]
fn a_choice_that_is_no_choice_says_so() {
    let first_line = |source: &str| load_error(source).lines().next().unwrap().to_owned();
    assert_eq!(
        first_line("local a = 1\nlocal b = .Txet"),
        "main.lua:2: astral has no choice called '.Txet'; did you mean 'Text'?"
    );
    assert_eq!(
        first_line("local b = .Reply"),
        "main.lua:1: '.Reply' has several meanings; write astral.NodeKind.Reply or astral.MessageAct.Reply or astral.MessageType.Reply"
    );
    assert_eq!(
        load_error("local value = f(.Text) + end\n"),
        "main.lua:1: unexpected symbol near 'end'\n    1 | local value = f(.Text) + end\n      |                          ^^^ here: unexpected symbol."
    );
}

#[test]
fn a_template_reads_a_choice_in_its_braces() {
    let mut lua = OwnedLua::new();
    assert!(lua.load(
        b"local function f(x) return x end return $\"{f(.Text)}\"",
        "=main.lua",
        Mode::Text
    ));
}

#[test]
fn a_mistyped_type_name_is_an_error() {
    let message = load_error("local fn f(data) if data is tablet then return end end");
    assert!(message.contains("tablet"), "{message}");
}

#[test]
fn asking_for_a_type_gives_what_type_gives() {
    let mut lua = OwnedLua::new();
    let source = b"local values = { 1, 1.5, 'a', true, false, {}, print, function() end, coroutine.create(print) }\n\
        for index = 1, #values + 1 do\n\
        local v = values[index]\n\
        assert((v is number) == (type(v) == 'number') and (v is string) == (type(v) == 'string'))\n\
        assert((v is table) == (type(v) == 'table') and (v is boolean) == (type(v) == 'boolean'))\n\
        assert((v is nil) == (type(v) == 'nil') and (v is function) == (type(v) == 'function'))\n\
        assert((v is userdata) == (type(v) == 'userdata'))\n\
        end";
    assert!(
        lua.load(source, "=main.lua", Mode::Text),
        "{:?}",
        lua.text(-1)
    );
    assert!(lua.pcall(0, 0), "{:?}", lua.text(-1));
}
