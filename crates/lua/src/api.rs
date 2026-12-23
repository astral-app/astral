use core::ffi::{c_char, c_int, c_uint, c_void};

pub enum LuaState {}

pub enum LuaDebug {}

pub type Integer = i64;
pub type Number = f64;
pub type Alloc = unsafe extern "C" fn(*mut c_void, *mut c_void, usize, usize) -> *mut c_void;
pub type Hook = unsafe extern "C" fn(*mut LuaState, *mut LuaDebug);
pub type Writer = unsafe extern "C" fn(*mut LuaState, *const c_void, usize, *mut c_void) -> c_int;
pub type CFunction = unsafe extern "C" fn(*mut LuaState) -> c_int;

pub const OK: c_int = 0;
pub const GCCOLLECT: c_int = 2;
pub const GCGEN: c_int = 7;
pub const TNIL: c_int = 0;
pub const TBOOLEAN: c_int = 1;
pub const TNUMBER: c_int = 3;
pub const TSTRING: c_int = 4;
pub const TTABLE: c_int = 5;
pub const MASKLINE: c_int = 1 << 2;
pub const MASKCOUNT: c_int = 1 << 3;
pub const HOOKLINE: c_int = 2;
pub const HOOKCOUNT: c_int = 3;
pub const RIDX_GLOBALS: Integer = 2;
pub const REGISTRYINDEX: c_int = -(c_int::MAX / 2 + 1000);

unsafe extern "C" {
    pub fn lua_newstate(allocate: Alloc, user: *mut c_void, seed: c_uint) -> *mut LuaState;
    pub fn lua_close(state: *mut LuaState);
    pub fn lua_getallocf(state: *mut LuaState, user: *mut *mut c_void) -> Alloc;
    pub fn lua_sethook(state: *mut LuaState, hook: Option<Hook>, mask: c_int, count: c_int);
    pub fn lua_tothread(state: *mut LuaState, index: c_int) -> *mut LuaState;
    pub fn lua_isyieldable(state: *mut LuaState) -> c_int;
    pub fn lua_yieldk(
        state: *mut LuaState,
        results: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    pub fn lua_getstack(state: *mut LuaState, level: c_int, record: *mut LuaDebug) -> c_int;
    pub fn lua_getinfo(state: *mut LuaState, what: *const c_char, record: *mut LuaDebug) -> c_int;
    pub fn lua_getlocal(
        state: *mut LuaState,
        record: *const LuaDebug,
        number: c_int,
    ) -> *const c_char;
    pub fn lua_getupvalue(state: *mut LuaState, function: c_int, number: c_int) -> *const c_char;
    pub fn lua_setupvalue(state: *mut LuaState, function: c_int, number: c_int) -> *const c_char;
    pub fn lua_settop(state: *mut LuaState, index: c_int);
    pub fn lua_absindex(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_type(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_toboolean(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_tointegerx(state: *mut LuaState, index: c_int, is_number: *mut c_int) -> Integer;
    pub fn lua_tonumberx(state: *mut LuaState, index: c_int, is_number: *mut c_int) -> Number;
    pub fn lua_isinteger(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_tolstring(state: *mut LuaState, index: c_int, length: *mut usize) -> *const c_char;
    pub fn lua_rawlen(state: *mut LuaState, index: c_int) -> u64;
    pub fn lua_checkstack(state: *mut LuaState, slots: c_int) -> c_int;
    pub fn lua_getmetatable(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_setmetatable(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_getfield(state: *mut LuaState, index: c_int, key: *const c_char) -> c_int;
    pub fn lua_setfield(state: *mut LuaState, index: c_int, key: *const c_char);
    pub fn lua_setglobal(state: *mut LuaState, name: *const c_char);
    pub fn lua_pushvalue(state: *mut LuaState, index: c_int);
    pub fn lua_pushnil(state: *mut LuaState);
    pub fn lua_pushboolean(state: *mut LuaState, value: c_int);
    pub fn lua_pushinteger(state: *mut LuaState, value: Integer);
    pub fn lua_pushnumber(state: *mut LuaState, value: Number);
    pub fn lua_pushlstring(
        state: *mut LuaState,
        text: *const c_char,
        length: usize,
    ) -> *const c_char;
    pub fn lua_pushexternalstring(
        state: *mut LuaState,
        text: *const c_char,
        length: usize,
        release: Option<Alloc>,
        owner: *mut c_void,
    ) -> *const c_char;
    pub fn lua_createtable(state: *mut LuaState, array: c_int, record: c_int);
    pub fn lua_rawequal(state: *mut LuaState, left: c_int, right: c_int) -> c_int;
    pub fn lua_next(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_rawgeti(state: *mut LuaState, index: c_int, position: Integer) -> c_int;
    pub fn lua_rawseti(state: *mut LuaState, index: c_int, position: Integer);
    pub fn lua_gettop(state: *mut LuaState) -> c_int;
    pub fn lua_topointer(state: *mut LuaState, index: c_int) -> *const c_void;
    pub fn lua_rotate(state: *mut LuaState, index: c_int, count: c_int);
    pub fn lua_copy(state: *mut LuaState, from: c_int, to: c_int);
    pub fn lua_isstring(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_isnumber(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_pushcclosure(state: *mut LuaState, function: CFunction, upvalues: c_int);
    pub fn lua_pushlightuserdata(state: *mut LuaState, pointer: *mut c_void);
    pub fn lua_getglobal(state: *mut LuaState, name: *const c_char) -> c_int;
    pub fn lua_gettable(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_settable(state: *mut LuaState, index: c_int);
    pub fn lua_rawget(state: *mut LuaState, index: c_int) -> c_int;
    pub fn lua_rawset(state: *mut LuaState, index: c_int);
    pub fn lua_callk(
        state: *mut LuaState,
        arguments: c_int,
        results: c_int,
        context: isize,
        continuation: *const c_void,
    );
    pub fn luaL_ref(state: *mut LuaState, table: c_int) -> c_int;
    pub fn luaL_unref(state: *mut LuaState, table: c_int, reference: c_int);
    pub fn luaL_len(state: *mut LuaState, index: c_int) -> Integer;
    pub fn luaL_checklstring(
        state: *mut LuaState,
        index: c_int,
        length: *mut usize,
    ) -> *const c_char;
    pub fn luaL_tolstring(state: *mut LuaState, index: c_int, length: *mut usize) -> *const c_char;
    pub fn lua_dump(state: *mut LuaState, writer: Writer, data: *mut c_void, strip: c_int)
    -> c_int;
    pub fn luaL_newstate() -> *mut LuaState;
    pub fn lua_gc(state: *mut LuaState, what: c_int, ...) -> c_int;
    pub fn lua_touserdata(state: *mut LuaState, index: c_int) -> *mut c_void;
    pub fn lua_newuserdatauv(state: *mut LuaState, size: usize, user_values: c_int) -> *mut c_void;
    pub fn luaL_newmetatable(state: *mut LuaState, name: *const c_char) -> c_int;
    pub fn luaL_testudata(state: *mut LuaState, index: c_int, name: *const c_char) -> *mut c_void;
    pub fn lua_error(state: *mut LuaState) -> c_int;
    pub fn lua_pcallk(
        state: *mut LuaState,
        arguments: c_int,
        results: c_int,
        handler: c_int,
        context: isize,
        continuation: *const c_void,
    ) -> c_int;
    #[link_name = "luaL_loadbufferx"]
    fn pluto_loadbufferx(
        state: *mut LuaState,
        buffer: *const c_char,
        size: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    pub fn luaL_requiref(state: *mut LuaState, name: *const c_char, open: CFunction, global: c_int);
    pub fn luaL_error(state: *mut LuaState, format: *const c_char, ...) -> c_int;
    pub fn luaopen_base(state: *mut LuaState) -> c_int;
    pub fn luaopen_table(state: *mut LuaState) -> c_int;
    pub fn luaopen_string(state: *mut LuaState) -> c_int;
    pub fn luaopen_math(state: *mut LuaState) -> c_int;
    pub fn luaopen_utf8(state: *mut LuaState) -> c_int;
    pub fn luaopen_coroutine(state: *mut LuaState) -> c_int;
    pub fn luaopen_base64(state: *mut LuaState) -> c_int;
    pub fn luaopen_base32(state: *mut LuaState) -> c_int;
    pub fn luaopen_base58(state: *mut LuaState) -> c_int;
    pub fn luaopen_debug(state: *mut LuaState) -> c_int;
    pub fn luaopen_crypto(state: *mut LuaState) -> c_int;
    pub fn luaopen_url(state: *mut LuaState) -> c_int;
    pub fn luaopen_xml(state: *mut LuaState) -> c_int;
    pub fn luaopen_bigint(state: *mut LuaState) -> c_int;
    pub fn luaopen_buffer(state: *mut LuaState) -> c_int;
    pub fn luaopen_canvas(state: *mut LuaState) -> c_int;
}

pub unsafe fn pop(state: *mut LuaState, count: c_int) {
    unsafe { lua_settop(state, -count - 1) };
}

pub unsafe fn new_table(state: *mut LuaState) {
    unsafe { lua_createtable(state, 0, 0) };
}

pub unsafe fn to_integer(state: *mut LuaState, index: c_int) -> Integer {
    unsafe { lua_tointegerx(state, index, core::ptr::null_mut()) }
}

pub unsafe fn to_number(state: *mut LuaState, index: c_int) -> Number {
    unsafe { lua_tonumberx(state, index, core::ptr::null_mut()) }
}

pub unsafe fn to_bytes<'a>(state: *mut LuaState, index: c_int) -> Option<&'a [u8]> {
    let mut length = 0;
    let text = unsafe { lua_tolstring(state, index, &mut length) };
    (!text.is_null()).then(|| unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) })
}

pub unsafe fn pcall(state: *mut LuaState, arguments: c_int, results: c_int) -> c_int {
    unsafe { lua_pcallk(state, arguments, results, 0, 0, core::ptr::null()) }
}

pub const TNONE: c_int = -1;
pub const TLIGHTUSERDATA: c_int = 2;
pub const TUSERDATA: c_int = 7;
pub const TFUNCTION: c_int = 6;
pub const NOREF: c_int = -2;
pub const REFNIL: c_int = -1;

pub fn upvalue_index(index: c_int) -> c_int {
    REGISTRYINDEX - index
}

pub unsafe fn insert(state: *mut LuaState, index: c_int) {
    unsafe { lua_rotate(state, index, 1) };
}

pub unsafe fn remove(state: *mut LuaState, index: c_int) {
    unsafe {
        lua_rotate(state, index, -1);
        pop(state, 1);
    }
}

pub unsafe fn call(state: *mut LuaState, arguments: c_int, results: c_int) {
    unsafe { lua_callk(state, arguments, results, 0, core::ptr::null()) };
}

pub unsafe fn is_function(state: *mut LuaState, index: c_int) -> bool {
    unsafe { lua_type(state, index) == TFUNCTION }
}

pub unsafe fn is_table(state: *mut LuaState, index: c_int) -> bool {
    unsafe { lua_type(state, index) == TTABLE }
}

pub unsafe fn is_none_or_nil(state: *mut LuaState, index: c_int) -> bool {
    unsafe { lua_type(state, index) <= TNIL }
}

pub unsafe fn push_bytes(state: *mut LuaState, bytes: &[u8]) {
    unsafe { lua_pushlstring(state, bytes.as_ptr().cast(), bytes.len()) };
}

pub unsafe fn push_str(state: *mut LuaState, text: &str) {
    unsafe { push_bytes(state, text.as_bytes()) };
}

#[cfg(feature = "rust-vm")]
pub unsafe fn set_field(state: *mut LuaState, index: c_int, key: &str) {
    unsafe { astral_pluto_capi::set_field(state.cast(), index, key) };
}

#[cfg(feature = "rust-vm")]
pub unsafe fn get_field(state: *mut LuaState, index: c_int, key: &str) -> c_int {
    unsafe { astral_pluto_capi::get_field(state.cast(), index, key) }
}

#[cfg(not(feature = "rust-vm"))]
pub unsafe fn set_field(state: *mut LuaState, index: c_int, key: &str) {
    let key = std::ffi::CString::new(key).unwrap_or_default();
    unsafe { lua_setfield(state, index, key.as_ptr()) };
}

#[cfg(not(feature = "rust-vm"))]
pub unsafe fn get_field(state: *mut LuaState, index: c_int, key: &str) -> c_int {
    let key = std::ffi::CString::new(key).unwrap_or_default();
    unsafe { lua_getfield(state, index, key.as_ptr()) }
}

pub unsafe fn reference(state: *mut LuaState) -> c_int {
    unsafe { luaL_ref(state, REGISTRYINDEX) }
}

pub unsafe fn release(state: *mut LuaState, reference: c_int) {
    if !state.is_null() && reference != NOREF {
        unsafe { luaL_unref(state, REGISTRYINDEX, reference) };
    }
}

pub unsafe fn push_reference(state: *mut LuaState, reference: c_int) {
    unsafe { lua_rawgeti(state, REGISTRYINDEX, Integer::from(reference)) };
}

#[allow(non_snake_case)]
/// # Safety
///
/// `buffer` must point to `size` readable bytes, and `name` and `mode` must be null-terminated strings.
pub unsafe fn luaL_loadbufferx(
    state: *mut LuaState,
    buffer: *const c_char,
    size: usize,
    name: *const c_char,
    mode: *const c_char,
) -> c_int {
    let source = unsafe { core::slice::from_raw_parts(buffer.cast::<u8>(), size) };
    let desugared = crate::fn_keyword::desugar(source);
    crate::unavailable_libraries::keep_linked();

    let status = unsafe {
        pluto_loadbufferx(
            state,
            desugared.as_ptr().cast(),
            desugared.len(),
            name,
            mode,
        )
    };

    if status != OK && matches!(desugared, std::borrow::Cow::Owned(_)) {
        unsafe { restore_error(state, source) };
    }

    status
}

/// # Safety
///
/// `state` must hold the error message of a failed load at the top of its stack.
unsafe fn restore_error(state: *mut LuaState, source: &[u8]) {
    let mut length = 0;
    let text = unsafe { lua_tolstring(state, -1, &mut length) };
    if text.is_null() {
        return;
    }
    let message = unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) };
    let restored = crate::fn_keyword::restore_message(&String::from_utf8_lossy(message), source);
    unsafe {
        lua_settop(state, -2);
        lua_pushlstring(state, restored.as_ptr().cast(), restored.len());
    }
}

const EXTRA_SPACE: usize = core::mem::size_of::<*mut c_void>();

/// # Safety
///
/// `state` must be a live Lua thread.
pub unsafe fn extra_space(state: *mut LuaState) -> *mut usize {
    unsafe { state.cast::<u8>().sub(EXTRA_SPACE).cast::<usize>() }
}
