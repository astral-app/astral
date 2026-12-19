use core::ffi::{CStr, c_int};

use astral_pluto::hashes::{self, Value};

use super::compression::{self, Deflated, Wrapper};
use crate::api::{self as lua, LuaState};

const CONSTANT_FUNCTIONS: [&CStr; 11] = [
    c"sha1", c"sha256", c"sha384", c"sha512", c"md5", c"fnv1", c"fnv1a", c"fnv1a32", c"joaat",
    c"crc32", c"crc32c",
];

const WITHDRAWN_FUNCTIONS: [&CStr; 20] = [
    c"lua",
    c"lookup3",
    c"whirlpool",
    c"superfasthash",
    c"murmur1",
    c"murmur2",
    c"murmur2a",
    c"murmur64a",
    c"murmur64b",
    c"murmur2neutral",
    c"ripemd160",
    c"generatekeypair",
    c"exportkey",
    c"importkey",
    c"derive",
    c"encrypt",
    c"decrypt",
    c"sign",
    c"verify",
    c"x25519",
];

type Outcome = Result<Pushed, String>;

enum Pushed {
    Bytes(Vec<u8>),
    Integer(i64),
    Gunzipped(Vec<u8>, bool),
    Inflated(Deflated),
}

unsafe fn push_flag(state: *mut LuaState, key: &CStr, value: bool) {
    unsafe {
        lua::lua_pushboolean(state, c_int::from(value));
        lua::lua_setfield(state, -2, key.as_ptr());
    }
}

unsafe fn value_at(state: *mut LuaState, index: c_int) -> Value {
    unsafe {
        match lua::lua_type(state, index) {
            lua::TBOOLEAN => Value::Bool(lua::lua_toboolean(state, index) != 0),
            lua::TNUMBER if lua::lua_isinteger(state, index) != 0 => {
                Value::Int(lua::lua_tointegerx(state, index, core::ptr::null_mut()))
            }
            lua::TNUMBER => Value::Float(lua::lua_tonumberx(state, index, core::ptr::null_mut())),
            lua::TSTRING => Value::Str(bytes_at(state, index).unwrap_or_default().to_vec()),
            _ => Value::Nil,
        }
    }
}

unsafe fn bytes_at<'a>(state: *mut LuaState, index: c_int) -> Option<&'a [u8]> {
    let kind = unsafe { lua::lua_type(state, index) };

    if kind != lua::TSTRING && kind != lua::TNUMBER {
        return None;
    }

    let mut length = 0;
    let text = unsafe { lua::lua_tolstring(state, index, &mut length) };
    Some(unsafe { core::slice::from_raw_parts(text.cast::<u8>(), length) })
}

unsafe fn required_bytes<'a>(state: *mut LuaState, index: c_int) -> Result<&'a [u8], String> {
    unsafe { bytes_at(state, index) }
        .ok_or_else(|| format!("bad argument #{index} (string expected)"))
}

unsafe fn required_integer(state: *mut LuaState, index: c_int) -> Result<i64, String> {
    let mut is_number = 0;
    let value = unsafe { lua::lua_tointegerx(state, index, &mut is_number) };

    if is_number == 0 {
        return Err(format!("bad argument #{index} (number expected)"));
    }

    Ok(value)
}

unsafe fn function_name(state: *mut LuaState) -> Vec<u8> {
    unsafe { bytes_at(state, lua::upvalue_index(1)) }
        .unwrap_or_default()
        .to_vec()
}

unsafe fn finish(state: *mut LuaState, outcome: Outcome) -> c_int {
    let failure = match outcome {
        Ok(Pushed::Bytes(bytes)) => {
            unsafe { lua::lua_pushlstring(state, bytes.as_ptr().cast(), bytes.len()) };
            return 1;
        }
        Ok(Pushed::Integer(value)) => {
            unsafe { lua::lua_pushinteger(state, value) };
            return 1;
        }
        Ok(Pushed::Gunzipped(bytes, matched)) => {
            unsafe {
                lua::lua_pushlstring(state, bytes.as_ptr().cast(), bytes.len());
                lua::lua_pushboolean(state, c_int::from(matched));
            }

            return 2;
        }
        Ok(Pushed::Inflated(inflated)) => {
            unsafe {
                lua::lua_pushlstring(state, inflated.data.as_ptr().cast(), inflated.data.len());
                lua::lua_createtable(state, 0, 3);
                lua::lua_pushinteger(state, inflated.consumed as i64);
                lua::lua_setfield(state, -2, c"compressed_size".as_ptr());
                push_flag(state, c"checksum_present", inflated.checksum_present);
                push_flag(state, c"checksum_mismatch", inflated.checksum_mismatch);
            }

            return 2;
        }
        Err(message) => message,
    };

    unsafe { lua::lua_pushlstring(state, failure.as_ptr().cast(), failure.len()) };
    drop(failure);
    unsafe { lua::lua_error(state) }
}

unsafe fn constant(state: *mut LuaState) -> Outcome {
    let name = unsafe { function_name(state) };
    let arguments = unsafe { [value_at(state, 1), value_at(state, 2)] };

    match hashes::constant(&name, &arguments)? {
        Value::Str(bytes) => Ok(Pushed::Bytes(bytes)),
        Value::Int(value) => Ok(Pushed::Integer(value)),
        _ => Err("unexpected hash result".to_owned()),
    }
}

unsafe fn hmac(state: *mut LuaState) -> Outcome {
    let algorithm = unsafe { required_bytes(state, 1)? };
    let key = unsafe { required_bytes(state, 2)? };
    let data = unsafe { required_bytes(state, 3)? };
    let binary = unsafe { lua::lua_toboolean(state, 4) != 0 };
    let digest = hashes::hmac(algorithm, key, data).ok_or_else(|| {
        format!(
            "unknown hash algorithm '{}'",
            String::from_utf8_lossy(algorithm)
        )
    })?;
    Ok(Pushed::Bytes(if binary {
        digest
    } else {
        hashes::hex(&digest)
    }))
}

fn random_u64() -> Result<u64, String> {
    let bytes = crate::host::crypto::random(8)?;
    let mut word = [0u8; 8];
    word.copy_from_slice(&bytes);
    Ok(u64::from_le_bytes(word))
}

fn random_between(low: i64, high: i64) -> Result<i64, String> {
    let span = high.wrapping_sub(low) as u64;

    if span == u64::MAX {
        return Ok(random_u64()? as i64);
    }

    let range = span + 1;
    let limit = u64::MAX - (u64::MAX % range);

    loop {
        let draw = random_u64()?;

        if draw < limit {
            return Ok(low.wrapping_add((draw % range) as i64));
        }
    }
}

unsafe fn random(state: *mut LuaState) -> Outcome {
    let (low, high) = match unsafe { lua::lua_gettop(state) } {
        0 => (1, 0),
        1 => (1, unsafe { required_integer(state, 1)? }),
        2 => unsafe { (required_integer(state, 1)?, required_integer(state, 2)?) },
        _ => return Err("wrong number of arguments".to_owned()),
    };

    if high == 0 {
        return Ok(Pushed::Integer(random_u64()? as i64));
    }

    if low > high {
        return Err("bad argument #1 (interval is empty)".to_owned());
    }

    Ok(Pushed::Integer(random_between(low, high)?))
}

unsafe fn simple(state: *mut LuaState) -> Outcome {
    let name = unsafe { function_name(state) };
    let data = unsafe { required_bytes(state, 1)? };

    let hash = match name.as_slice() {
        b"adler32" => i64::from(hashes::adler32(data)),
        b"djb2" => hashes::djb2(data) as i64,
        b"sdbm" => hashes::sdbm(data) as i64,
        _ => hashes::times33(data) as i64,
    };

    Ok(Pushed::Integer(hash))
}

fn lzf_withdrawn() -> String {
    "lzf compression is not available to astral plugins; use deflate, zlib or gzip".to_owned()
}

fn wrapper_named(name: &[u8]) -> Result<Wrapper, String> {
    if name == b"lzf" {
        return Err(lzf_withdrawn());
    }

    Wrapper::named(name).ok_or_else(|| "unknown algorithm".to_owned())
}

unsafe fn compress(state: *mut LuaState) -> Outcome {
    let data = unsafe { required_bytes(state, 1)? };
    let wrapper = wrapper_named(unsafe { required_bytes(state, 2)? })?;

    let level = match unsafe { lua::lua_type(state, 3) } {
        lua::TNONE | lua::TNIL => 6,
        _ => (unsafe { required_integer(state, 3)? }) & 0xff,
    };

    Ok(Pushed::Bytes(compression::compress(
        data,
        wrapper,
        level as u32,
    )?))
}

unsafe fn optional_limit(state: *mut LuaState, index: c_int) -> Result<usize, String> {
    match unsafe { lua::lua_type(state, index) } {
        lua::TNONE | lua::TNIL => Ok(compression::DEFAULT_LIMIT),
        _ => {
            let limit = unsafe { required_integer(state, index)? };
            Ok(usize::try_from(limit).unwrap_or(compression::DEFAULT_LIMIT))
        }
    }
}

unsafe fn relative_offset(
    state: *mut LuaState,
    index: c_int,
    size: usize,
) -> Result<usize, String> {
    let position = unsafe { required_integer(state, index)? };

    let offset = if position > 0 {
        position as usize - 1
    } else if position == 0 {
        0
    } else {
        size.saturating_sub(position.unsigned_abs() as usize)
    };

    if offset > size {
        return Err("offset out of range".to_owned());
    }

    Ok(offset)
}

const WITH_LIMIT: c_int = 3;
const WITH_OFFSET_AND_LIMIT: c_int = 4;

unsafe fn decompress(state: *mut LuaState) -> Outcome {
    let data = unsafe { required_bytes(state, 1)? };
    let second_is_name = unsafe { lua::lua_type(state, 2) } == lua::TSTRING;

    let (name, offset, limit): (&[u8], usize, usize) = match unsafe { lua::lua_gettop(state) } {
        1 => (b"deflate", 0, compression::DEFAULT_LIMIT),
        2 if second_is_name => unsafe {
            (required_bytes(state, 2)?, 0, compression::DEFAULT_LIMIT)
        },
        2 => (b"deflate", 0, unsafe { optional_limit(state, 2)? }),
        WITH_LIMIT if second_is_name => unsafe {
            (required_bytes(state, 2)?, 0, optional_limit(state, 3)?)
        },
        WITH_LIMIT => unsafe {
            (
                b"deflate".as_slice(),
                relative_offset(state, 2, data.len())?,
                optional_limit(state, 3)?,
            )
        },
        WITH_OFFSET_AND_LIMIT => unsafe {
            (
                required_bytes(state, 2)?,
                relative_offset(state, 3, data.len())?,
                optional_limit(state, 4)?,
            )
        },
        _ => return Err("wrong number of arguments".to_owned()),
    };

    let data = &data[offset..];

    match wrapper_named(name)? {
        Wrapper::Gzip => {
            let (bytes, matched, _) = compression::gunzip(data, limit)?;
            Ok(Pushed::Gunzipped(bytes, matched))
        }
        Wrapper::Raw => Ok(Pushed::Inflated(compression::decompress_any(data, limit)?)),
        Wrapper::Zlib => Err("unknown algorithm".to_owned()),
    }
}

unsafe fn withdrawn(state: *mut LuaState) -> Outcome {
    let name = unsafe { function_name(state) };
    Err(format!(
        "crypto.{} is not available to astral plugins; use astral.crypto",
        String::from_utf8_lossy(&name)
    ))
}

macro_rules! entry {
    ($name:ident, $body:ident) => {
        unsafe extern "C" fn $name(state: *mut LuaState) -> c_int {
            let outcome = unsafe { $body(state) };
            unsafe { finish(state, outcome) }
        }
    };
}

entry!(constant_entry, constant);
entry!(hmac_entry, hmac);
entry!(random_entry, random);
entry!(simple_entry, simple);
entry!(withdrawn_entry, withdrawn);
entry!(compress_entry, compress);
entry!(decompress_entry, decompress);

unsafe fn register(state: *mut LuaState, name: &CStr, function: lua::CFunction) {
    unsafe {
        lua::lua_pushlstring(state, name.as_ptr(), name.to_bytes().len());
        lua::lua_pushcclosure(state, function, 1);
        lua::lua_setfield(state, -2, name.as_ptr());
    }
}

/// Opens the Rust `crypto` library: Pluto's hashes, `hmac` and `random`; `compress` and `decompress` for deflate, zlib and gzip; key and cipher functions point to `astral.crypto`.
pub unsafe extern "C" fn open_crypto(state: *mut LuaState) -> c_int {
    unsafe {
        lua::lua_createtable(state, 0, 40);

        for name in CONSTANT_FUNCTIONS {
            register(state, name, constant_entry);
        }

        for name in [c"adler32", c"djb2", c"sdbm", c"times33"] {
            register(state, name, simple_entry);
        }

        for name in WITHDRAWN_FUNCTIONS {
            register(state, name, withdrawn_entry);
        }

        register(state, c"hmac", hmac_entry);
        register(state, c"random", random_entry);
        register(state, c"compress", compress_entry);
        register(state, c"decompress", decompress_entry);
    }

    1
}
