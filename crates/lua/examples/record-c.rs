use astral_lua::api as lua;
fn main() {
    let path = std::env::args().nth(1).expect("script");
    let source = std::fs::read(&path).expect("source");
    let name = std::ffi::CString::new(format!("@{}", path.rsplit('/').next().unwrap())).unwrap();
    unsafe {
        let state = lua::luaL_newstate();
        for (name, open) in [
            (c"_G", lua::luaopen_base as lua::CFunction),
            (c"table", lua::luaopen_table),
            (c"string", lua::luaopen_string),
            (c"math", lua::luaopen_math),
            (c"utf8", lua::luaopen_utf8),
            (c"coroutine", lua::luaopen_coroutine),
        ] {
            lua::luaL_requiref(state, name.as_ptr(), open, 1);
            lua::lua_settop(state, 0);
        }
        let mut status = lua::luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            name.as_ptr(),
            c"t".as_ptr(),
        );
        if status == lua::OK {
            status = lua::lua_pcallk(state, 0, 0, 0, 0, std::ptr::null());
        }
        if status != lua::OK {
            eprintln!(
                "{}",
                String::from_utf8_lossy(lua::to_bytes(state, -1).unwrap_or_default())
            );
        }
    }
}
