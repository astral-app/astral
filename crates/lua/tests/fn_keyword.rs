use astral_lua::fn_keyword::desugar;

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
