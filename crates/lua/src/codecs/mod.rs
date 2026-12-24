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

use core::ffi::c_int;

use crate::api::{HostFunction, Outcome};
use crate::handle::Lua;

fn give(lua: &mut Lua, bytes: &[u8]) -> Outcome {
    lua.push_bytes(bytes);

    Ok(1)
}

/// How far a codec gets in one step of the budget when it looks at every byte.
const BYTES_PER_STEP: usize = 8;

/// The text at `index`, after paying `steps` for every eight bytes of it.
fn paid_bytes(lua: &mut Lua, index: c_int, steps: usize) -> Result<&[u8], String> {
    let length = lua.check_bytes(index)?.len();
    lua.charge((length / BYTES_PER_STEP + 1).saturating_mul(steps))?;
    lua.reserve(length)?;

    lua.check_bytes(index)
}

/// The text at `index`, after paying for work that grows with the square of its length.
fn paid_square(lua: &mut Lua, index: c_int) -> Result<&[u8], String> {
    let length = lua.check_bytes(index)?.len();
    lua.charge(length.saturating_mul(length) / BYTES_PER_STEP)?;

    lua.check_bytes(index)
}

fn flag(lua: &Lua, default: bool) -> bool {
    if lua.top() >= 2 {
        lua.to_bool(2)
    } else {
        default
    }
}

fn base64_encode(lua: &mut Lua) -> Outcome {
    let padded = flag(lua, true);
    let encoded = base64::encode(paid_bytes(lua, 1, 1)?, padded);

    give(lua, &encoded)
}

fn base64_decode(lua: &mut Lua) -> Outcome {
    let decoded = base64::decode(paid_bytes(lua, 1, 2)?);

    give(lua, &decoded)
}

fn base64_url_encode(lua: &mut Lua) -> Outcome {
    let padded = flag(lua, false);
    let encoded = base64::url_encode(paid_bytes(lua, 1, 1)?, padded);

    give(lua, &encoded)
}

fn base64_url_decode(lua: &mut Lua) -> Outcome {
    let decoded = base64::url_decode(paid_bytes(lua, 1, 2)?);

    give(lua, &decoded)
}

fn base32_encode(lua: &mut Lua) -> Outcome {
    let padded = flag(lua, true);
    let encoded = base32::encode(paid_bytes(lua, 1, 2)?, padded);

    give(lua, &encoded)
}

fn base32_decode(lua: &mut Lua) -> Outcome {
    let decoded = base32::decode(paid_bytes(lua, 1, 2)?);

    give(lua, &decoded)
}

fn base58_encode(lua: &mut Lua) -> Outcome {
    let padded = flag(lua, false);
    let data = paid_square(lua, 1)?;

    let encoded = if padded {
        base58::encode_with_padding(data)
    } else {
        base58::encode(data)
    };

    give(lua, &encoded)
}

fn base58_decode(lua: &mut Lua) -> Outcome {
    let decoded = base58::decode(paid_square(lua, 1)?);

    give(lua, &decoded)
}

fn library(lua: &mut Lua, functions: &[(&str, HostFunction)]) -> Outcome {
    lua.create_table(0, functions.len() as c_int);

    for (name, function) in functions {
        lua.push_function(*function);
        lua.set_field(-2, name);
    }

    Ok(1)
}

/// Opens the Rust `base64` library with Pluto's `encode`, `decode`, `urlencode` and `urldecode`.
pub fn open_base64(lua: &mut Lua) -> Outcome {
    library(
        lua,
        &[
            ("encode", base64_encode),
            ("decode", base64_decode),
            ("urlencode", base64_url_encode),
            ("urldecode", base64_url_decode),
        ],
    )
}

/// Opens the Rust `base32` library with Pluto's `encode` and `decode`.
pub fn open_base32(lua: &mut Lua) -> Outcome {
    library(lua, &[("encode", base32_encode), ("decode", base32_decode)])
}

/// Opens the Rust `base58` library with Pluto's `encode` and `decode`.
pub fn open_base58(lua: &mut Lua) -> Outcome {
    library(lua, &[("encode", base58_encode), ("decode", base58_decode)])
}
