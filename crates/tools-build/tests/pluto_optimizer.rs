use std::ffi::CStr;

use astral_core::lua::api as lua;

const LIBRARIES: [(&CStr, lua::CFunction); 5] = [
    (c"_G", lua::luaopen_base),
    (c"table", lua::luaopen_table),
    (c"string", lua::luaopen_string),
    (c"math", lua::luaopen_math),
    (c"coroutine", lua::luaopen_coroutine),
];

const SNIPPETS: [&str; 15] = [
    "local process local function call() return process() end function process() return 7 end return call()",
    "return 'a' .. 'b' .. 'c'",
    "local x = 'pre' return x .. 'fix' .. 1",
    "local a = 'x' local b = a .. 'y' .. 'z' return b",
    "return ('a' .. 'b') .. ('c' .. 'd')",
    "local n = 3 return 'n' .. n .. 'm' .. 'k'",
    "return 'a' .. 'b' + 0 == nil",
    "local limit = 10 local total = 0 for i = 1, limit do total += i end return total",
    "local x = 1 x = x + 1 return x",
    "local x = 1 local function bump() x++ end bump() return x",
    "local x = 1 do local x = 2 x = 3 end return x",
    "local unused = 5 local function never() return unused end return 'ok'",
    "local function helper() return 41 end local function unused() return helper() end return helper() + 1",
    "local greeting = 'hi' local function make() return function() return greeting .. '!' end end return make()()",
    "local t = {} local k = 'key' t[k] = 'v' return t.key .. #k",
];

fn run(bytecode: &[u8]) -> String {
    let state = unsafe { lua::luaL_newstate() };
    for (name, open) in LIBRARIES {
        unsafe {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
    }
    let status = unsafe {
        lua::luaL_loadbufferx(
            state,
            bytecode.as_ptr().cast(),
            bytecode.len(),
            c"=snippet".as_ptr(),
            c"b".as_ptr(),
        )
    };
    let status = if status == lua::OK {
        unsafe { lua::lua_pcallk(state, 0, 1, 0, 0, std::ptr::null()) }
    } else {
        status
    };
    let mut length = 0;
    let text = unsafe { lua::luaL_tolstring(state, -1, &mut length) };
    let bytes = unsafe { std::slice::from_raw_parts(text.cast::<u8>(), length) };
    let result = format!("{status}: {}", String::from_utf8_lossy(bytes));
    unsafe { lua::lua_close(state) };
    result
}

#[test]
fn optimized_snippets_behave_the_same() {
    for snippet in SNIPPETS {
        let plain = astral_pluto::compile(snippet.as_bytes(), "=snippet").unwrap();
        let optimized = astral_pluto::compile_optimized(snippet.as_bytes(), "=snippet").unwrap();
        assert_eq!(astral_pluto::verify(&optimized), Ok(()), "{snippet}");
        assert_eq!(run(&optimized), run(&plain), "{snippet}");
    }
}

#[test]
fn optimizer_shrinks_constant_work() {
    let listing = astral_pluto::listing_optimized(
        b"local name = 'astral' local function unused() end return 'hello ' .. 'from ' .. name",
        "=snippet",
    )
    .unwrap();
    assert!(!listing.contains("CONCAT"), "{listing}");
    assert!(!listing.contains("CLOSURE"), "{listing}");
    assert!(listing.contains("hello from astral"), "{listing}");
}

fn sources(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            found.push(path);
        }
    }
}

#[test]
fn optimized_plugins_verify() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/addons");
    let mut files = Vec::new();
    sources(&root, &mut files);
    for path in files {
        let raw = std::fs::read(&path).unwrap();
        let source = astral_core::lua::fn_keyword::desugar(&raw);
        if astral_pluto::compile(&source, "=plugin").is_err() {
            continue;
        }
        let optimized = astral_pluto::compile_optimized(&source, "=plugin")
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(
            astral_pluto::verify(&optimized),
            Ok(()),
            "{}",
            path.display()
        );
    }
}
