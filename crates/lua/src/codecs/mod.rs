pub mod base32;
pub mod base58;
pub mod base64;
pub mod bigint;
pub mod buffer;
pub mod canvas;
pub mod compression;
pub mod crypto;
pub mod resource;
pub mod url;
pub mod xml;

use core::ffi::{CStr, c_int};

use crate::api::{self as lua, CFunction, LuaState};

type Codec = fn(&[u8], bool) -> Vec<u8>;

unsafe fn checked_bytes<'a>(state: *mut LuaState, index: c_int) -> &'a [u8] {
    let mut length = 0;
    let text = unsafe { lua::luaL_checklstring(state, index, &mut length) };
    unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) }
}

unsafe fn flag(state: *mut LuaState, default: bool) -> bool {
    if unsafe { lua::lua_gettop(state) } >= 2 {
        unsafe { lua::lua_toboolean(state, 2) != 0 }
    } else {
        default
    }
}

unsafe fn push(state: *mut LuaState, bytes: &[u8]) -> c_int {
    unsafe { lua::lua_pushlstring(state, bytes.as_ptr().cast(), bytes.len()) };
    1
}

unsafe fn run(state: *mut LuaState, codec: Codec, default_flag: bool) -> c_int {
    let input = unsafe { checked_bytes(state, 1) };
    let enabled = unsafe { flag(state, default_flag) };
    let output = codec(input, enabled);
    unsafe { push(state, &output) }
}

macro_rules! lua_function {
    ($name:ident, $codec:expr, $default:expr) => {
        unsafe extern "C" fn $name(state: *mut LuaState) -> c_int {
            unsafe { run(state, $codec, $default) }
        }
    };
}

lua_function!(base64_encode, base64::encode, true);
lua_function!(base64_decode, |data, _| base64::decode(data), false);
lua_function!(base64_url_encode, base64::url_encode, false);
lua_function!(base64_url_decode, |data, _| base64::url_decode(data), false);
lua_function!(base32_encode, base32::encode, true);
lua_function!(base32_decode, |data, _| base32::decode(data), false);
lua_function!(
    base58_encode,
    |data, pad| if pad {
        base58::encode_with_padding(data)
    } else {
        base58::encode(data)
    },
    false
);
lua_function!(base58_decode, |data, _| base58::decode(data), false);

unsafe fn library(state: *mut LuaState, functions: &[(&CStr, CFunction)]) -> c_int {
    unsafe { lua::lua_createtable(state, 0, functions.len() as c_int) };
    for (name, function) in functions {
        unsafe {
            lua::lua_pushcclosure(state, *function, 0);
            lua::lua_setfield(state, -2, name.as_ptr());
        }
    }
    1
}

/// Opens the Rust `base64` library with Pluto's `encode`, `decode`, `urlencode` and `urldecode`.
pub unsafe extern "C" fn open_base64(state: *mut LuaState) -> c_int {
    unsafe {
        library(
            state,
            &[
                (c"encode", base64_encode),
                (c"decode", base64_decode),
                (c"urlencode", base64_url_encode),
                (c"urldecode", base64_url_decode),
            ],
        )
    }
}

/// Opens the Rust `base32` library with Pluto's `encode` and `decode`.
pub unsafe extern "C" fn open_base32(state: *mut LuaState) -> c_int {
    unsafe {
        library(
            state,
            &[(c"encode", base32_encode), (c"decode", base32_decode)],
        )
    }
}

/// Opens the Rust `base58` library with Pluto's `encode` and `decode`.
pub unsafe extern "C" fn open_base58(state: *mut LuaState) -> c_int {
    unsafe {
        library(
            state,
            &[(c"encode", base58_encode), (c"decode", base58_decode)],
        )
    }
}
