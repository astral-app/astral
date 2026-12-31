use std::io::Read;

use crate::handle::Lua;
use astral_base::crypto::{hex, sha256};
use astral_pluto_vm::randomness;

use super::api::Outcome;

const BLOCK: usize = 64;
const INNER_PAD: u8 = 0x36;
const OUTER_PAD: u8 = 0x5c;
const MAX_INPUT: usize = 2 << 20;
const MAX_RANDOM: usize = 1024;

fn input<'a>(lua: &'a Lua, index: i32, what: &str) -> Result<&'a [u8], String> {
    let bytes = lua.check_bytes(index)?;

    if bytes.len() > MAX_INPUT {
        return Err(format!("astral.crypto.{what}: input exceeds 2 MB"));
    }

    Ok(bytes)
}

fn wants_raw(lua: &Lua, index: i32) -> bool {
    lua.text(index).as_deref() == Some("raw")
}

fn push_digest(lua: &mut Lua, digest: &[u8], raw: bool) {
    if raw {
        lua.push_bytes(digest);
    } else {
        lua.push_str(&hex(digest));
    }
}

pub fn hmac_sha256_bytes(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; BLOCK];

    if key.len() > BLOCK {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let mut inner: Vec<u8> = block.iter().map(|byte| byte ^ INNER_PAD).collect();
    inner.extend_from_slice(message);
    let mut outer: Vec<u8> = block.iter().map(|byte| byte ^ OUTER_PAD).collect();
    outer.extend_from_slice(&sha256(&inner));
    sha256(&outer)
}

pub fn random(length: usize) -> Result<Vec<u8>, String> {
    let mut bytes = vec![0u8; length];

    if randomness::fill(&mut bytes) {
        return Ok(bytes);
    }

    std::fs::File::open("/dev/urandom")
        .and_then(|mut source| source.read_exact(&mut bytes))
        .map_err(|error| format!("astral.crypto: no system randomness: {error}"))?;

    Ok(bytes)
}

pub fn uuid_v4() -> Result<String, String> {
    let mut bytes = random(16)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let text = hex(&bytes);

    Ok(format!(
        "{}-{}-{}-{}-{}",
        &text[..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..]
    ))
}

pub fn constant_time_equal(left: &[u8], right: &[u8]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .fold(0u8, |difference, (mine, theirs)| {
                difference | (mine ^ theirs)
            })
            == 0
}

pub fn sha256_hash(lua: &mut Lua) -> Outcome {
    let digest = sha256(input(lua, 1, "sha256")?);
    let raw = wants_raw(lua, 2);
    push_digest(lua, &digest, raw);

    Ok(1)
}

pub fn hmac_sha256(lua: &mut Lua) -> Outcome {
    let digest = hmac_sha256_bytes(input(lua, 1, "hmac_sha256")?, input(lua, 2, "hmac_sha256")?);
    let raw = wants_raw(lua, 3);
    push_digest(lua, &digest, raw);

    Ok(1)
}

pub fn random_bytes(lua: &mut Lua) -> Outcome {
    let length = usize::try_from(lua.check_integer(1)?).unwrap_or(0);

    if length == 0 || length > MAX_RANDOM {
        return Err(format!(
            "astral.crypto.random_bytes: length must be 1 to {MAX_RANDOM}"
        ));
    }

    let bytes = random(length)?;
    lua.push_bytes(&bytes);

    Ok(1)
}

pub fn uuid(lua: &mut Lua) -> Outcome {
    let text = uuid_v4()?;
    lua.push_str(&text);

    Ok(1)
}

pub fn equal(lua: &mut Lua) -> Outcome {
    let same = constant_time_equal(lua.check_bytes(1)?, lua.check_bytes(2)?);
    lua.push_bool(same);

    Ok(1)
}
