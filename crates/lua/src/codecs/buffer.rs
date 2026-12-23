use core::ffi::c_int;

use super::resource::{Resource, argument_bytes, host_functions};
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::host::api::Outcome;

const CAPACITY: usize = 8 << 20;
const BUFFER: Resource<Vec<u8>> = Resource::new(c"astral:buffer", "buffer");

fn new(lua: &mut Lua) -> Outcome {
    BUFFER.push(lua, Vec::new());
    Ok(1)
}

fn append(lua: &mut Lua) -> Outcome {
    let addition = argument_bytes(lua, 2)?.to_vec();
    let buffer = BUFFER.at(lua, 1)?;

    if buffer.len() + addition.len() > CAPACITY {
        return Err("allocation failed".to_owned());
    }

    buffer.extend(addition);
    Ok(0)
}

fn text(lua: &mut Lua) -> Outcome {
    unsafe { lua::push_bytes(lua.as_ptr(), BUFFER.view(lua, 1)?) };
    Ok(1)
}

host_functions! {
    buffer_new => new;
    buffer_append => append;
    buffer_tostring => text;
}

/// Opens Pluto's `buffer` library, for building a long string from many pieces.
pub unsafe extern "C" fn open_buffer(state: *mut LuaState) -> c_int {
    BUFFER.open(
        &mut unsafe { Lua::from_raw(state) },
        &[
            (c"new", buffer_new),
            (c"append", buffer_append),
            (c"tostring", buffer_tostring),
        ],
        &[(c"__tostring", buffer_tostring)],
    )
}
