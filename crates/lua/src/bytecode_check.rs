use core::ffi::c_int;

use crate::api as lua;

pub const ERRSYNTAX: c_int = 3;
const SIGNATURE: u8 = 0x1b;

pub fn check(source: &[u8]) -> Result<(), String> {
    if source.first() != Some(&SIGNATURE) {
        return Ok(());
    }
    astral_pluto::verify(source).map_err(|error| format!("rejected bytecode: {error}"))
}

/// # Safety
///
/// `state` must be a live Lua state with room for one stack slot.
pub unsafe fn push_rejection(state: *mut lua::LuaState, message: &str) -> c_int {
    unsafe { lua::lua_pushlstring(state, message.as_ptr().cast(), message.len()) };
    ERRSYNTAX
}
