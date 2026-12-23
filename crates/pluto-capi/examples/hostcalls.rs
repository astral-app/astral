use core::ffi::{c_char, c_int, c_void};
use std::hint::black_box;
use std::time::Instant;

enum LuaState {}
type CFunction = unsafe extern "C" fn(*mut LuaState) -> c_int;

unsafe extern "C" {
    fn luaL_newstate() -> *mut LuaState;
    fn lua_close(state: *mut LuaState);
    fn luaL_loadbufferx(
        state: *mut LuaState,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_pcallk(
        state: *mut LuaState,
        arguments: c_int,
        results: c_int,
        handler: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    fn lua_tointegerx(state: *mut LuaState, index: c_int, is_number: *mut c_int) -> i64;
    fn lua_pushinteger(state: *mut LuaState, value: i64);
    fn lua_pushcclosure(state: *mut LuaState, function: CFunction, upvalues: c_int);
    fn lua_setglobal(state: *mut LuaState, name: *const c_char);
    fn lua_getfield(state: *mut LuaState, index: c_int, name: *const c_char) -> c_int;
    fn lua_settop(state: *mut LuaState, index: c_int);
}

unsafe extern "C" fn add(state: *mut LuaState) -> c_int {
    unsafe {
        let left = lua_tointegerx(state, 1, core::ptr::null_mut());
        let right = lua_tointegerx(state, 2, core::ptr::null_mut());
        lua_pushinteger(state, left + right);
    }
    1
}

unsafe extern "C" fn field(state: *mut LuaState) -> c_int {
    unsafe {
        lua_getfield(state, 1, c"name".as_ptr());
    }
    1
}

unsafe extern "C" fn nothing(_: *mut LuaState) -> c_int {
    0
}

fn main() {
    black_box(astral_pluto_capi::OK);
    let scripts = [
        (
            "add",
            "local t = 0 for i = 1, 5000000 do t = add(t, i) end return t",
        ),
        (
            "field",
            "local m = { name = 'ada' } local n = 0 for i = 1, 5000000 do if field(m) == 'ada' then n = n + 1 end end return n",
        ),
        ("nothing", "for i = 1, 5000000 do nothing(i) end return 0"),
    ];
    unsafe {
        let state = luaL_newstate();
        for (name, body) in [
            (c"add", add as CFunction),
            (c"field", field),
            (c"nothing", nothing),
        ] {
            lua_pushcclosure(state, body, 0);
            lua_setglobal(state, name.as_ptr());
        }
        for (name, source) in scripts {
            let mut best = f64::MAX;
            for _ in 0..5 {
                luaL_loadbufferx(
                    state,
                    source.as_ptr().cast(),
                    source.len(),
                    c"bench".as_ptr(),
                    core::ptr::null(),
                );
                let start = Instant::now();
                let status = lua_pcallk(state, 0, 1, 0, 0, core::ptr::null());
                best = best.min(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(status, 0);
                lua_settop(state, 0);
            }
            println!("{name}: {best:.1} ms");
        }
        lua_close(state);
    }
}
