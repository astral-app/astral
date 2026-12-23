use core::ffi::{CStr, c_char, c_int, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use astral_pluto_capi::{MULTRET, OK, REGISTRYINDEX};

enum LuaState {}

type CFunction = unsafe extern "C" fn(*mut LuaState) -> c_int;

type Hook = unsafe extern "C" fn(*mut LuaState, *mut c_void);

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
    fn lua_tolstring(state: *mut LuaState, index: c_int, length: *mut usize) -> *const c_char;
    fn lua_tointegerx(state: *mut LuaState, index: c_int, is_number: *mut c_int) -> i64;
    fn lua_pushinteger(state: *mut LuaState, value: i64);
    fn lua_pushstring(state: *mut LuaState, text: *const c_char) -> *const c_char;
    fn lua_pushcclosure(state: *mut LuaState, function: CFunction, upvalues: c_int);
    fn lua_setglobal(state: *mut LuaState, name: *const c_char);
    fn lua_getglobal(state: *mut LuaState, name: *const c_char) -> c_int;
    fn lua_settop(state: *mut LuaState, index: c_int);
    fn lua_copy(state: *mut LuaState, from: c_int, to: c_int);
    fn lua_gettop(state: *mut LuaState) -> c_int;
    fn lua_error(state: *mut LuaState) -> c_int;
    fn lua_tothread(state: *mut LuaState, index: c_int) -> *mut LuaState;
    fn lua_isyieldable(state: *mut LuaState) -> c_int;
    fn lua_yieldk(
        state: *mut LuaState,
        results: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    fn lua_newuserdatauv(state: *mut LuaState, size: usize, user_values: c_int) -> *mut c_void;
    fn luaL_newmetatable(state: *mut LuaState, name: *const c_char) -> c_int;
    fn lua_setmetatable(state: *mut LuaState, index: c_int) -> c_int;
    fn luaL_testudata(state: *mut LuaState, index: c_int, name: *const c_char) -> *mut c_void;
    fn luaL_ref(state: *mut LuaState, table: c_int) -> c_int;
    fn lua_rawgeti(state: *mut LuaState, index: c_int, position: i64) -> c_int;
    fn lua_next(state: *mut LuaState, index: c_int) -> c_int;
    fn lua_pushnil(state: *mut LuaState);
    fn lua_sethook(state: *mut LuaState, hook: Option<Hook>, mask: c_int, count: c_int);
    fn lua_getstack(state: *mut LuaState, level: c_int, record: *mut c_void) -> c_int;
    fn lua_getinfo(state: *mut LuaState, what: *const c_char, record: *mut c_void) -> c_int;
    fn lua_tonumberx(state: *mut LuaState, index: c_int, is_number: *mut c_int) -> f64;
    fn lua_callk(
        state: *mut LuaState,
        arguments: c_int,
        results: c_int,
        context: isize,
        continuation: *const c_void,
    );
}

const UPVALUE_ONE: c_int = REGISTRYINDEX - 1;
const RECORD_BYTES: usize = 256;
const CURRENT_LINE_OFFSET: usize = 48;

fn run(state: *mut LuaState, source: &str) -> Result<String, String> {
    unsafe {
        let loaded = luaL_loadbufferx(
            state,
            source.as_ptr().cast(),
            source.len(),
            c"=test".as_ptr(),
            core::ptr::null(),
        );
        if loaded != OK {
            return Err(top_text(state));
        }
        let status = lua_pcallk(state, 0, 1, 0, 0, core::ptr::null());
        let text = top_text(state);
        lua_settop(state, 0);
        if status == OK { Ok(text) } else { Err(text) }
    }
}

fn top_text(state: *mut LuaState) -> String {
    let mut length = 0;
    let text = unsafe { lua_tolstring(state, -1, &mut length) };
    if text.is_null() {
        return "<non-string>".to_owned();
    }
    let bytes = unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) };
    String::from_utf8_lossy(bytes).into_owned()
}

unsafe extern "C" fn counter(state: *mut LuaState) -> c_int {
    unsafe {
        let current = lua_tointegerx(state, UPVALUE_ONE, core::ptr::null_mut());
        let step = lua_tointegerx(state, 1, core::ptr::null_mut());
        lua_pushinteger(state, current + step);
        lua_pushinteger(state, current + step);
        lua_copy(state, -1, UPVALUE_ONE);
        lua_settop(state, -2);
        1
    }
}

unsafe extern "C" fn fail(state: *mut LuaState) -> c_int {
    unsafe {
        lua_pushstring(state, c"failed in C".as_ptr());
        lua_error(state)
    }
}

unsafe extern "C" fn call_back(state: *mut LuaState) -> c_int {
    unsafe {
        lua_callk(state, 0, 1, 0, core::ptr::null());
        lua_pushstring(state, c"unreachable".as_ptr());
        1
    }
}

#[test]
fn loads_and_runs_text() {
    let state = unsafe { luaL_newstate() };
    assert_eq!(run(state, "return tostring(6 * 7)"), Ok("42".to_owned()));
    assert_eq!(run(state, "return utf8.char(72, 105)"), Ok("Hi".to_owned()));
    unsafe { lua_close(state) };
}

#[test]
fn c_closures_keep_their_upvalues() {
    let state = unsafe { luaL_newstate() };
    unsafe {
        lua_pushinteger(state, 10);
        lua_pushcclosure(state, counter, 1);
        lua_setglobal(state, c"count".as_ptr());
    }
    assert_eq!(
        run(state, "count(1); count(2); return tostring(count(3))"),
        Ok("16".to_owned())
    );
    unsafe { lua_close(state) };
}

unsafe extern "C" fn yield_from_c(state: *mut LuaState) -> c_int {
    unsafe { lua_yieldk(state, 0, 0, core::ptr::null()) }
}

#[test]
fn states_are_never_yieldable_threads() {
    let state = unsafe { luaL_newstate() };
    assert_eq!(unsafe { lua_isyieldable(state) }, 0);
    assert!(run(state, "return coroutine.create(function() end)").is_ok());
    assert!(unsafe { lua_tothread(state, -1) }.is_null());
    unsafe {
        lua_pushcclosure(state, yield_from_c, 0);
        lua_setglobal(state, c"yield_from_c".as_ptr());
    }
    assert_eq!(
        run(
            state,
            "local ok, message = pcall(yield_from_c); return message"
        ),
        Ok("attempt to yield from outside a coroutine".to_owned())
    );
    unsafe { lua_close(state) };
}

#[test]
fn errors_raised_in_c_reach_pcall() {
    let state = unsafe { luaL_newstate() };
    unsafe {
        lua_pushcclosure(state, fail, 0);
        lua_setglobal(state, c"fail".as_ptr());
        lua_pushcclosure(state, call_back, 0);
        lua_setglobal(state, c"call_back".as_ptr());
    }
    assert_eq!(
        run(state, "local ok, message = pcall(fail); return message"),
        Ok("failed in C".to_owned())
    );
    assert_eq!(
        run(
            state,
            "return select(2, pcall(call_back, function() error('inner', 0) end))"
        ),
        Ok("inner".to_owned())
    );
    assert_eq!(run(state, "fail()"), Err("failed in C".to_owned()));
    unsafe { lua_close(state) };
}

#[test]
fn userdata_matches_its_named_metatable() {
    let state = unsafe { luaL_newstate() };
    unsafe {
        let data = lua_newuserdatauv(state, 8, 0).cast::<u64>();
        *data = 0xfeed;
        luaL_newmetatable(state, c"astral.view".as_ptr());
        lua_setmetatable(state, -2);
        let found = luaL_testudata(state, -1, c"astral.view".as_ptr()).cast::<u64>();
        assert_eq!(*found, 0xfeed);
        assert!(luaL_testudata(state, -1, c"other".as_ptr()).is_null());
        lua_setglobal(state, c"view".as_ptr());
    }
    assert_eq!(run(state, "return type(view)"), Ok("userdata".to_owned()));
    unsafe { lua_close(state) };
}

#[test]
fn registry_references_and_iteration() {
    let state = unsafe { luaL_newstate() };
    unsafe {
        lua_pushstring(state, c"kept".as_ptr());
        let reference = luaL_ref(state, REGISTRYINDEX);
        assert_eq!(lua_gettop(state), 0);
        lua_rawgeti(state, REGISTRYINDEX, i64::from(reference));
        assert_eq!(top_text(state), "kept");
        lua_settop(state, 0);
    }
    run(state, "pairs_source = { a = 1, b = 2, c = 3 }").expect("table");
    unsafe {
        lua_getglobal(state, c"pairs_source".as_ptr());
        lua_pushnil(state);
        let mut sum = 0.0;
        while lua_next(state, 1) != 0 {
            sum += lua_tonumberx(state, -1, core::ptr::null_mut());
            lua_settop(state, -2);
        }
        assert_eq!(sum, 6.0);
        lua_settop(state, 0);
    }
    unsafe { lua_close(state) };
}

static HOOK_CALLS: AtomicUsize = AtomicUsize::new(0);
static LAST_LINE: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn stop_after_budget(state: *mut LuaState, record: *mut c_void) {
    let mut frame = [0u8; RECORD_BYTES];
    unsafe {
        if lua_getstack(state, 0, frame.as_mut_ptr().cast()) != 0
            && lua_getinfo(state, c"Sl".as_ptr(), frame.as_mut_ptr().cast()) != 0
        {
            let line = frame
                .as_ptr()
                .add(CURRENT_LINE_OFFSET)
                .cast::<c_int>()
                .read_unaligned();
            LAST_LINE.store(line as usize, Ordering::Relaxed);
        }
        if HOOK_CALLS.fetch_add(1, Ordering::Relaxed) >= 10 {
            lua_pushstring(state, c"budget spent".as_ptr());
            lua_error(state);
        }
    }
    let _ = record;
}

#[test]
fn count_hooks_stop_runaway_loops() {
    let state = unsafe { luaL_newstate() };
    unsafe { lua_sethook(state, Some(stop_after_budget), 1 << 3, 100) };
    assert_eq!(
        run(state, "local n = 0\nwhile true do\n  n = n + 1\nend"),
        Err("budget spent".to_owned())
    );
    assert!(matches!(LAST_LINE.load(Ordering::Relaxed), 2..=4));
    unsafe { lua_close(state) };
}

#[test]
fn call_with_multiple_results() {
    let state = unsafe { luaL_newstate() };
    run(state, "function pair() return 1, 2 end").expect("define");
    unsafe {
        lua_getglobal(state, c"pair".as_ptr());
        assert_eq!(lua_pcallk(state, 0, MULTRET, 0, 0, core::ptr::null()), OK);
        assert_eq!(lua_gettop(state), 2);
        let text = CStr::from_ptr(lua_tolstring(state, 2, core::ptr::null_mut()));
        assert_eq!(text.to_bytes(), b"2");
    }
    unsafe { lua_close(state) };
}

unsafe extern "C" fn fail_then_call(state: *mut LuaState) -> c_int {
    unsafe {
        lua_pushstring(state, c"first".as_ptr());
        lua_error(state);
        lua_getglobal(state, c"count".as_ptr());
        lua_pushinteger(state, 1);
        lua_pcallk(state, 1, 0, 0, 0, core::ptr::null())
    }
}

#[test]
fn a_nested_call_leaves_an_earlier_error_alone() {
    let state = unsafe { luaL_newstate() };
    unsafe {
        lua_pushinteger(state, 0);
        lua_pushcclosure(state, counter, 1);
        lua_setglobal(state, c"count".as_ptr());
        lua_pushcclosure(state, fail_then_call, 0);
        lua_setglobal(state, c"fail".as_ptr());
    }
    assert_eq!(
        run(
            state,
            "local ok, why = pcall(fail) return tostring(ok) .. why"
        ),
        Ok("falsefirst".to_owned())
    );
    assert_eq!(run(state, "return tostring(count(1))"), Ok("2".to_owned()));
    unsafe { lua_close(state) };
}
