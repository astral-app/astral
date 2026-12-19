use core::ffi::{CStr, c_int};

use crate::api::{self as lua, CFunction, LuaState};
use crate::host::api::{
    astral_lua_json_array, astral_lua_json_decode, astral_lua_json_encode, guarded,
};
use crate::host::regex;

pub unsafe extern "C" fn desugar(state: *mut LuaState) -> c_int {
    let source = unsafe { lua::to_bytes(state, 1) }.unwrap_or_default();
    let desugared = crate::fn_keyword::desugar(source);
    unsafe { lua::lua_pushlstring(state, desugared.as_ptr().cast(), desugared.len()) };
    1
}

unsafe extern "C" fn regex_new(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, regex::new) }
}

unsafe extern "C" fn regex_match(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, regex::match_text) }
}

unsafe extern "C" fn regex_search(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, regex::search) }
}

unsafe extern "C" fn regex_replace(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, regex::replace) }
}

unsafe extern "C" fn regex_substitute(state: *mut LuaState) -> c_int {
    unsafe { guarded(state, regex::substitute_text) }
}

const REGEX: [(&str, CFunction); 5] = [
    ("new", regex_new),
    ("match", regex_match),
    ("search", regex_search),
    ("replace", regex_replace),
    ("substitute", regex_substitute),
];

const JSON: [(&str, CFunction); 3] = [
    ("decode", astral_lua_json_decode),
    ("encode", astral_lua_json_encode),
    ("array", astral_lua_json_array),
];

unsafe fn push_functions(state: *mut LuaState, functions: &[(&str, CFunction)]) {
    unsafe {
        lua::new_table(state);

        for (name, function) in functions {
            lua::lua_pushcclosure(state, *function, 0);
            lua::set_field(state, -2, name);
        }
    }
}

unsafe fn install_regex(state: *mut LuaState) {
    unsafe {
        push_functions(state, &REGEX);
        lua::lua_pushvalue(state, -1);
        lua::set_field(state, -2, "__index");
        lua::lua_pushvalue(state, -1);
        lua::set_field(state, lua::REGISTRYINDEX, regex::REGISTRY_KEY);
        lua::lua_setglobal(state, c"regex".as_ptr());
    }
}

unsafe fn install_json(state: *mut LuaState, name: &CStr) {
    unsafe {
        push_functions(state, &JSON);
        lua::lua_setglobal(state, name.as_ptr());
    }
}

pub unsafe fn install(state: *mut LuaState) {
    unsafe {
        install_regex(state);
        install_json(state, c"json");
        lua::lua_pushcclosure(state, desugar, 0);
        lua::lua_setglobal(state, c"native_desugar".as_ptr());
    }
}
