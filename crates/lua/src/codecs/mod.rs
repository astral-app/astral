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

fn flag(lua: &Lua, default: bool) -> bool {
    if lua.top() >= 2 {
        lua.to_bool(2)
    } else {
        default
    }
}

fn base64_encode(lua: &mut Lua) -> Outcome {
    let encoded = base64::encode(lua.check_bytes(1)?, flag(lua, true));

    give(lua, &encoded)
}

fn base64_decode(lua: &mut Lua) -> Outcome {
    let decoded = base64::decode(lua.check_bytes(1)?);

    give(lua, &decoded)
}

fn base64_url_encode(lua: &mut Lua) -> Outcome {
    let encoded = base64::url_encode(lua.check_bytes(1)?, flag(lua, false));

    give(lua, &encoded)
}

fn base64_url_decode(lua: &mut Lua) -> Outcome {
    let decoded = base64::url_decode(lua.check_bytes(1)?);

    give(lua, &decoded)
}

fn base32_encode(lua: &mut Lua) -> Outcome {
    let encoded = base32::encode(lua.check_bytes(1)?, flag(lua, true));

    give(lua, &encoded)
}

fn base32_decode(lua: &mut Lua) -> Outcome {
    let decoded = base32::decode(lua.check_bytes(1)?);

    give(lua, &decoded)
}

fn base58_encode(lua: &mut Lua) -> Outcome {
    let data = lua.check_bytes(1)?;

    let encoded = if flag(lua, false) {
        base58::encode_with_padding(data)
    } else {
        base58::encode(data)
    };

    give(lua, &encoded)
}

fn base58_decode(lua: &mut Lua) -> Outcome {
    let decoded = base58::decode(lua.check_bytes(1)?);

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
