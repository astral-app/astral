use core::ffi::CStr;

use crate::api::{self as lua, LuaState};

const ANCHOR: &CStr = c"astral.table_metatable";
const NEW_TABLE: &[u8] = b"return {}";

/// Roots Pluto's shared default table metatable in the registry; Pluto's collector never marks it and frees it once no live table uses it.
///
/// # Safety
///
/// `state` must be a valid Lua state with the `table` library already open.
pub unsafe fn pin(state: *mut LuaState) -> bool {
    let Ok(bytecode) = astral_pluto::compile(NEW_TABLE, "=astral") else {
        return false;
    };
    unsafe {
        let top = lua::lua_gettop(state);
        let loaded = lua::luaL_loadbufferx(
            state,
            bytecode.as_ptr().cast(),
            bytecode.len(),
            c"=astral".as_ptr(),
            c"b".as_ptr(),
        );
        let pinned = loaded == lua::OK
            && lua::lua_pcallk(state, 0, 1, 0, 0, core::ptr::null()) == lua::OK
            && lua::lua_getmetatable(state, -1) != 0;
        if pinned {
            lua::lua_setfield(state, lua::REGISTRYINDEX, ANCHOR.as_ptr());
        }
        lua::lua_settop(state, top);
        pinned
    }
}
