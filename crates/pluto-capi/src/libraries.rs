use core::ffi::c_int;

use astral_pluto_vm::Value;

use crate::state::{LuaState, state};

fn push_global(pointer: *mut LuaState, name: &str) -> c_int {
    let lua = state(pointer);
    let library = lua.vm().global(name);
    lua.push(library);
    1
}

fn push_empty(pointer: *mut LuaState) -> c_int {
    let lua = state(pointer);
    let table = lua.vm().new_table();
    lua.push(Value::Table(table));
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_base(pointer: *mut LuaState) -> c_int {
    let lua = state(pointer);
    let globals = Value::Table(lua.vm().globals.clone());
    lua.push(globals);
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_table(pointer: *mut LuaState) -> c_int {
    push_global(pointer, "table")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_string(pointer: *mut LuaState) -> c_int {
    push_global(pointer, "string")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_math(pointer: *mut LuaState) -> c_int {
    push_global(pointer, "math")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_utf8(pointer: *mut LuaState) -> c_int {
    push_global(pointer, "utf8")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_coroutine(pointer: *mut LuaState) -> c_int {
    push_global(pointer, "coroutine")
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_debug(pointer: *mut LuaState) -> c_int {
    let lua = state(pointer);
    let library = lua.vm().debug_library();
    lua.push(Value::Table(library));
    1
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_url(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_xml(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_bigint(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_buffer(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_canvas(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_base64(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_base32(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_base58(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn luaopen_crypto(pointer: *mut LuaState) -> c_int {
    push_empty(pointer)
}
