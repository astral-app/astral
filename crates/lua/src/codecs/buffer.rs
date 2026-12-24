use super::resource::Resource;
use crate::api::Outcome;
use crate::handle::Lua;

const CAPACITY: usize = 8 << 20;
const BUFFER: Resource<Vec<u8>> = Resource::new("astral:buffer", "buffer");

fn new(lua: &mut Lua) -> Outcome {
    BUFFER.push(lua, Vec::new(), 0)?;
    Ok(1)
}

fn append(lua: &mut Lua) -> Outcome {
    let addition = super::paid_bytes(lua, 2, 1)?.to_vec();
    let buffer = BUFFER.at(lua, 1)?;
    let mut buffer = buffer.borrow_mut();

    if buffer.len() + addition.len() > CAPACITY {
        return Err("allocation failed".to_owned());
    }

    buffer.extend(addition);
    BUFFER.resized(lua, 1, buffer.capacity());
    Ok(0)
}

fn text(lua: &mut Lua) -> Outcome {
    let buffer = BUFFER.at(lua, 1)?;
    let buffer = buffer.borrow();
    lua.charge(buffer.len() / super::BYTES_PER_STEP)?;
    lua.reserve(buffer.len())?;
    lua.push_bytes(&buffer);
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
