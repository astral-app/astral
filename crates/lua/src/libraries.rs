use crate::api::{HostFunction, Outcome};
use crate::handle::Lua;

pub const STANDARD: [(&str, HostFunction); 6] = [
    ("_G", open_base),
    ("table", open_table),
    ("string", open_string),
    ("math", open_math),
    ("utf8", open_utf8),
    ("coroutine", open_coroutine),
];

pub fn open_base(lua: &mut Lua) -> Outcome {
    lua.push_globals();

    Ok(1)
}

pub fn open_table(lua: &mut Lua) -> Outcome {
    lua.push_library("table");

    Ok(1)
}

pub fn open_string(lua: &mut Lua) -> Outcome {
    lua.push_library("string");

    Ok(1)
}

pub fn open_math(lua: &mut Lua) -> Outcome {
    lua.push_library("math");

    Ok(1)
}

pub fn open_utf8(lua: &mut Lua) -> Outcome {
    lua.push_library("utf8");

    Ok(1)
}

pub fn open_coroutine(lua: &mut Lua) -> Outcome {
    lua.push_library("coroutine");

    Ok(1)
}

pub fn open_debug(lua: &mut Lua) -> Outcome {
    lua.push_debug_library();

    Ok(1)
}
