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

fn load_error(source: &str) -> String {
    use astral_lua::api as lua;
    let state = unsafe { lua::luaL_newstate() };
    let message = unsafe {
        lua::luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            c"=main.lua".as_ptr(),
            c"t".as_ptr(),
        );
        std::ffi::CStr::from_ptr(lua::lua_tolstring(state, -1, std::ptr::null_mut()))
            .to_string_lossy()
            .into_owned()
    };
    unsafe { lua::lua_close(state) };
    message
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
