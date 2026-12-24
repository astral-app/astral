use core::ffi::c_int;

use astral_pluto::hashes::{self, Value};

use super::compression::{self, Deflated, Wrapper};
use crate::api::{self as lua, HostFunction, Outcome};
use crate::handle::Lua;

const CONSTANT_FUNCTIONS: [&str; 11] = [
    "sha1", "sha256", "sha384", "sha512", "md5", "fnv1", "fnv1a", "fnv1a32", "joaat", "crc32",
    "crc32c",
];

const WITHDRAWN_FUNCTIONS: [&str; 20] = [
    "lua",
    "lookup3",
    "whirlpool",
    "superfasthash",
    "murmur1",
    "murmur2",
    "murmur2a",
    "murmur64a",
    "murmur64b",
    "murmur2neutral",
    "ripemd160",
    "generatekeypair",
    "exportkey",
    "importkey",
    "derive",
    "encrypt",
    "decrypt",
    "sign",
    "verify",
    "x25519",
];

const HASH_STEPS: usize = 4;
const COMPRESS_STEPS: usize = 16;
const DECOMPRESS_STEPS: usize = 4;

enum Pushed {
    Bytes(Vec<u8>),
    Integer(i64),
    Gunzipped(Vec<u8>, bool),
    Inflated(Deflated),
}

impl Pushed {
    fn length(&self) -> usize {
        match self {
            Pushed::Integer(_) => 0,
            Pushed::Bytes(bytes) | Pushed::Gunzipped(bytes, _) => bytes.len(),
            Pushed::Inflated(inflated) => inflated.data.len(),
        }
    }
}

fn push(lua: &mut Lua, pushed: Pushed) -> c_int {
    match pushed {
        Pushed::Bytes(bytes) => {
            lua.push_bytes(&bytes);

            1
        }
        Pushed::Integer(value) => {
            lua.push_integer(value);

            1
        }
        Pushed::Gunzipped(bytes, matched) => {
            lua.push_bytes(&bytes);
            lua.push_bool(matched);

            2
        }
        Pushed::Inflated(inflated) => {
            lua.push_bytes(&inflated.data);
            lua.create_table(0, 3);
            lua.push_integer(inflated.consumed as i64);
            lua.set_field(-2, "compressed_size");
            lua.set_flag("checksum_present", inflated.checksum_present);
            lua.set_flag("checksum_mismatch", inflated.checksum_mismatch);

            2
        }
    }
}

fn value_at(lua: &Lua, index: c_int) -> Value {
    match lua.kind(index) {
        lua::Type::Boolean => Value::Bool(lua.to_bool(index)),
        lua::Type::Number if lua.is_integer(index) => Value::Int(lua.to_integer(index)),
        lua::Type::Number => Value::Float(lua.to_number(index)),
        lua::Type::String => Value::Str(lua.bytes(index).unwrap_or_default().to_vec()),
        _ => Value::Nil,
    }
}

fn required_bytes(lua: &Lua, index: c_int) -> Result<&[u8], String> {
    lua.bytes(index)
        .ok_or_else(|| format!("bad argument #{index} (string expected)"))
}

fn required_integer(lua: &Lua, index: c_int) -> Result<i64, String> {
    lua.integer(index)
        .ok_or_else(|| format!("bad argument #{index} (number expected)"))
}

fn function_name(lua: &Lua) -> &[u8] {
    lua.bytes(lua::upvalue_index(1)).unwrap_or_default()
}

fn constant(lua: &Lua) -> Result<Pushed, String> {
    let name = function_name(lua);
    let arguments = [value_at(lua, 1), value_at(lua, 2)];

    match hashes::constant(name, &arguments)? {
        Value::Str(bytes) => Ok(Pushed::Bytes(bytes)),
        Value::Int(value) => Ok(Pushed::Integer(value)),
        _ => Err("unexpected hash result".to_owned()),
    }
}

fn hmac(lua: &Lua) -> Result<Pushed, String> {
    let algorithm = required_bytes(lua, 1)?;
    let key = required_bytes(lua, 2)?;
    let data = required_bytes(lua, 3)?;
    let binary = lua.to_bool(4);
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

fn random(lua: &Lua) -> Result<Pushed, String> {
    let (low, high) = match lua.top() {
        0 => (1, 0),
        1 => (1, required_integer(lua, 1)?),
        2 => (required_integer(lua, 1)?, required_integer(lua, 2)?),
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

fn simple(lua: &Lua) -> Result<Pushed, String> {
    let name = function_name(lua);
    let data = required_bytes(lua, 1)?;

    let hash = match name {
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

fn compress(lua: &Lua) -> Result<Pushed, String> {
    let data = required_bytes(lua, 1)?;
    let wrapper = wrapper_named(required_bytes(lua, 2)?)?;

    let level = match lua.kind(3) {
        lua::Type::None | lua::Type::Nil => 6,
        _ => (required_integer(lua, 3)?) & 0xff,
    };

    Ok(Pushed::Bytes(compression::compress(
        data,
        wrapper,
        level as u32,
    )?))
}

fn optional_limit(lua: &Lua, index: c_int) -> Result<usize, String> {
    match lua.kind(index) {
        lua::Type::None | lua::Type::Nil => Ok(compression::DEFAULT_LIMIT),
        _ => {
            let limit = required_integer(lua, index)?;
            Ok(usize::try_from(limit).unwrap_or(compression::DEFAULT_LIMIT))
        }
    }
}

fn relative_offset(lua: &Lua, index: c_int, size: usize) -> Result<usize, String> {
    let position = required_integer(lua, index)?;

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

fn decompress(lua: &Lua) -> Result<Pushed, String> {
    let data = required_bytes(lua, 1)?;
    let second_is_name = lua.kind(2) == lua::Type::String;

    let (name, offset, limit): (&[u8], usize, usize) = match lua.top() {
        1 => (b"deflate", 0, compression::DEFAULT_LIMIT),
        2 if second_is_name => (required_bytes(lua, 2)?, 0, compression::DEFAULT_LIMIT),
        2 => (b"deflate", 0, optional_limit(lua, 2)?),
        WITH_LIMIT if second_is_name => (required_bytes(lua, 2)?, 0, optional_limit(lua, 3)?),
        WITH_LIMIT => (
            b"deflate".as_slice(),
            relative_offset(lua, 2, data.len())?,
            optional_limit(lua, 3)?,
        ),
        WITH_OFFSET_AND_LIMIT => (
            required_bytes(lua, 2)?,
            relative_offset(lua, 3, data.len())?,
            optional_limit(lua, 4)?,
        ),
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

fn withdrawn(lua: &Lua) -> Result<Pushed, String> {
    let name = function_name(lua);
    Err(format!(
        "crypto.{} is not available to astral plugins; use astral.crypto",
        String::from_utf8_lossy(name)
    ))
}

fn register(lua: &mut Lua, name: &str, function: HostFunction) {
    lua.push_str(name);
    lua.push_closure(function, 1);
    lua.set_field(-2, name);
}

/// Opens the Rust `crypto` library: Pluto's hashes, `hmac` and `random`; `compress` and `decompress` for deflate, zlib and gzip; key and cipher functions point to `astral.crypto`.
pub fn open_crypto(lua: &mut Lua) -> Outcome {
    lua.create_table(0, 40);

    for name in CONSTANT_FUNCTIONS {
        register(lua, name, |lua| answer(lua, HASH_STEPS, constant));
    }

    for name in ["adler32", "djb2", "sdbm", "times33"] {
        register(lua, name, |lua| answer(lua, HASH_STEPS, simple));
    }

    for name in WITHDRAWN_FUNCTIONS {
        register(lua, name, |lua| answer(lua, 0, withdrawn));
    }

    register(lua, "hmac", |lua| answer(lua, HASH_STEPS, hmac));
    register(lua, "random", |lua| answer(lua, 0, random));
    register(lua, "compress", |lua| answer(lua, COMPRESS_STEPS, compress));
    register(lua, "decompress", |lua| {
        answer(lua, DECOMPRESS_STEPS, decompress)
    });

    Ok(1)
}

/// Runs a function that costs `steps` for every eight bytes it is given.
fn answer(lua: &mut Lua, steps: usize, compute: fn(&Lua) -> Result<Pushed, String>) -> Outcome {
    let given: usize = (1..=lua.top())
        .filter_map(|index| lua.bytes(index))
        .map(<[u8]>::len)
        .sum();
    lua.charge((given / super::BYTES_PER_STEP).saturating_mul(steps))?;
    let pushed = compute(lua)?;
    lua.charge(pushed.length() / super::BYTES_PER_STEP)?;
    lua.reserve(pushed.length())?;

    Ok(push(lua, pushed))
}
