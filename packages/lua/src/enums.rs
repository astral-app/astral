use core::ffi::c_int;

pub use astral_types::enums::*;

use crate::api::{self as lua, LuaState};

pub unsafe fn push_all(state: *mut LuaState) {
    let count = c_int::try_from(ALL.len() + ALL_NUMBERS.len()).unwrap_or(0);
    unsafe { lua::lua_createtable(state, 0, count) };

    for (name, members) in ALL {
        let size = c_int::try_from(members.len()).unwrap_or(0);
        unsafe { lua::lua_createtable(state, 0, size) };

        for (member, value) in *members {
            unsafe {
                lua::push_bytes(state, value.as_bytes());
                lua::set_field(state, -2, member);
            }
        }

        unsafe { lua::set_field(state, -2, name) };
    }

    for (name, members) in ALL_NUMBERS {
        let size = c_int::try_from(members.len()).unwrap_or(0);
        unsafe { lua::lua_createtable(state, 0, size) };

        for (member, value) in *members {
            unsafe {
                lua::lua_pushinteger(state, *value);
                lua::set_field(state, -2, member);
            }
        }

        unsafe { lua::set_field(state, -2, name) };
    }
}
