use core::ffi::c_int;

use super::resource::{argument_bytes, host_functions, push_bytes};
use crate::api::{self as lua, LuaState};
use crate::handle::Lua;
use crate::host::api::Outcome;

const HEX: &[u8; 16] = b"0123456789ABCDEF";

pub fn encode(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());

    for byte in text {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(byte) {
            out.push(*byte);
        } else {
            out.extend([
                b'%',
                HEX[usize::from(byte >> 4)],
                HEX[usize::from(byte & 15)],
            ]);
        }
    }

    out
}

fn hex_pair(pair: &[u8]) -> Option<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let last = digit(pair[1]);
    let value = match digit(pair[0]) {
        Some(first) => last.map_or(first, |last| first * 16 + last),
        None if pair[0] == b'+' => last?,
        None => return None,
    };

    u8::try_from(value).ok()
}

pub fn decode(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;

    while at < text.len() {
        let escaped = (text[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(hex_pair);

        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(text[at]);
                at += 1;
            }
        }
    }

    out
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Parts<'a> {
    pub scheme: &'a [u8],
    pub user: &'a [u8],
    pub pass: &'a [u8],
    pub host: &'a [u8],
    pub port: u16,
    pub path: &'a [u8],
    pub query: &'a [u8],
    pub fragment: &'a [u8],
}

fn position(text: &[u8], wanted: u8) -> Option<usize> {
    text.iter().position(|byte| *byte == wanted)
}

fn split_at_byte(text: &[u8], separator: u8) -> (&[u8], &[u8]) {
    match position(text, separator) {
        Some(at) => (&text[..at], &text[at + 1..]),
        None => (text, &[]),
    }
}

fn split_port(text: &[u8]) -> (u16, &[u8]) {
    let digits = text.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let port = core::str::from_utf8(&text[..digits])
        .ok()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or(0);

    (port, &text[digits..])
}

pub fn parse(uri: &[u8]) -> Parts<'_> {
    let mut parts = Parts::default();
    let mut rest = uri;
    let slashes = rest.windows(2).position(|pair| pair == b"//");

    if let Some(at) = position(rest, b':')
        && slashes.is_none_or(|slashes| slashes > at)
    {
        parts.scheme = &rest[..at];
        rest = &rest[at + 1..];
    }

    if rest.len() > 2 && rest.starts_with(b"//") {
        rest = &rest[2..];
    }

    let mut authority = b"/?#"
        .iter()
        .find_map(|end| position(rest, *end))
        .unwrap_or(rest.len());

    if let Some(at) = position(&rest[..authority], b'@') {
        (parts.user, parts.pass) = split_at_byte(&rest[..at], b':');
        rest = &rest[at + 1..];
        authority -= at + 1;
    }

    match position(&rest[..authority], b':') {
        Some(at) => {
            parts.host = &rest[..at];
            (parts.port, rest) = split_port(&rest[at + 1..]);
        }
        None => (parts.host, rest) = rest.split_at(authority),
    }

    match position(rest, b'?') {
        Some(at) => {
            parts.path = &rest[..at];
            (parts.query, parts.fragment) = split_at_byte(&rest[at + 1..], b'#');
        }
        None => (parts.path, parts.fragment) = split_at_byte(rest, b'#'),
    }

    parts
}

fn encode_argument(lua: &mut Lua) -> Outcome {
    let encoded = encode(argument_bytes(lua, 1)?);
    push_bytes(lua, &encoded)
}

fn decode_argument(lua: &mut Lua) -> Outcome {
    let decoded = decode(argument_bytes(lua, 1)?);
    push_bytes(lua, &decoded)
}

fn parse_argument(lua: &mut Lua) -> Outcome {
    let state = lua.as_ptr();
    let parts = parse(argument_bytes(lua, 1)?);

    unsafe {
        lua::lua_createtable(state, 0, 8);

        for (name, value) in [
            (c"scheme", parts.scheme),
            (c"host", parts.host),
            (c"user", parts.user),
            (c"pass", parts.pass),
            (c"path", parts.path),
            (c"query", parts.query),
            (c"fragment", parts.fragment),
        ] {
            lua::push_bytes(state, value);
            lua::lua_setfield(state, -2, name.as_ptr());
        }

        lua::lua_pushinteger(state, i64::from(parts.port));
        lua::lua_setfield(state, -2, c"port".as_ptr());
    }

    Ok(1)
}

host_functions! {
    url_encode => encode_argument;
    url_decode => decode_argument;
    url_parse => parse_argument;
}

/// Opens Pluto's `url` library: `encode`, `decode` and `parse`.
pub unsafe extern "C" fn open_url(state: *mut LuaState) -> c_int {
    unsafe {
        super::library(
            state,
            &[
                (c"encode", url_encode),
                (c"decode", url_decode),
                (c"parse", url_parse),
            ],
        )
    }
}
