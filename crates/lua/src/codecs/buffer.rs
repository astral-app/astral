use super::resource::Resource;
use crate::api::Outcome;
use crate::handle::Lua;

const CAPACITY: usize = 8 << 20;
const BUFFER: Resource<Vec<u8>> = Resource::new("astral:buffer", "buffer");

fn new(lua: &mut Lua) -> Outcome {
    BUFFER.push(lua, Vec::new());
    Ok(1)
}

fn append(lua: &mut Lua) -> Outcome {
    let addition = lua.check_bytes(2)?.to_vec();
    let buffer = BUFFER.at(lua, 1)?;
    let mut buffer = buffer.borrow_mut();

    if buffer.len() + addition.len() > CAPACITY {
        return Err("allocation failed".to_owned());
    }

    buffer.extend(addition);
    Ok(0)
}

fn text(lua: &mut Lua) -> Outcome {
    let buffer = BUFFER.at(lua, 1)?;
    lua.push_bytes(&buffer.borrow());
    Ok(1)
}

/// Opens Pluto's `buffer` library, for building a long string from many pieces.
pub fn open_buffer(lua: &mut Lua) -> Outcome {
    BUFFER.open(
        lua,
        &[("new", new), ("append", append), ("tostring", text)],
        &[("__tostring", text)],
    )
}
