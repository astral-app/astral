use crate::api::Outcome;
use crate::handle::Lua;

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

fn is_scheme(text: &[u8]) -> bool {
    text.first().is_some_and(u8::is_ascii_alphabetic)
        && text
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(byte))
}

/// The host, and whether a port follows it. The colons inside the brackets of an IPv6 address are not one.
fn split_host(authority: &[u8]) -> (&[u8], bool) {
    let bracketed = authority
        .starts_with(b"[")
        .then(|| position(authority, b']'))
        .flatten()
        .map_or(0, |end| end + 1);

    match position(&authority[bracketed..], b':') {
        Some(at) => (&authority[..bracketed + at], true),
        None => (authority, false),
    }
}

pub fn parse(uri: &[u8]) -> Parts<'_> {
    let mut parts = Parts::default();
    let mut rest = uri;

    if let Some(at) = position(rest, b':').filter(|at| is_scheme(&rest[..*at])) {
        parts.scheme = &rest[..at];
        rest = &rest[at + 1..];
    }

    if rest.len() > 2 && rest.starts_with(b"//") {
        rest = &rest[2..];
    }

    let mut authority = rest
        .iter()
        .position(|byte| b"/?#".contains(byte))
        .unwrap_or(rest.len());

    if let Some(at) = rest[..authority].iter().rposition(|byte| *byte == b'@') {
        (parts.user, parts.pass) = split_at_byte(&rest[..at], b':');
        rest = &rest[at + 1..];
        authority -= at + 1;
    }

    let (host, has_port) = split_host(&rest[..authority]);
    parts.host = host;

    if has_port {
        (parts.port, rest) = split_port(&rest[host.len() + 1..]);
    } else {
        rest = &rest[authority..];
    }

    (rest, parts.fragment) = split_at_byte(rest, b'#');
    (parts.path, parts.query) = split_at_byte(rest, b'?');
    parts
}

fn encode_argument(lua: &mut Lua) -> Outcome {
    let encoded = encode(super::paid_bytes(lua, 1, 2)?);
    super::give(lua, &encoded)
}

fn decode_argument(lua: &mut Lua) -> Outcome {
    let decoded = decode(super::paid_bytes(lua, 1, 2)?);
    super::give(lua, &decoded)
}

fn parse_argument(lua: &mut Lua) -> Outcome {
    let uri = super::paid_bytes(lua, 1, 1)?.to_vec();
    let parts = parse(&uri);
    lua.create_table(0, 8);

    for (name, value) in [
        ("scheme", parts.scheme),
        ("host", parts.host),
        ("user", parts.user),
        ("pass", parts.pass),
        ("path", parts.path),
        ("query", parts.query),
        ("fragment", parts.fragment),
    ] {
        lua.push_bytes(value);
        lua.set_field(-2, name);
    }

    lua.push_integer(i64::from(parts.port));
    lua.set_field(-2, "port");

    Ok(1)
}

/// Opens Pluto's `url` library: `encode`, `decode` and `parse`.
pub fn open_url(lua: &mut Lua) -> Outcome {
    super::library(
        lua,
        &[
            ("encode", encode_argument),
            ("decode", decode_argument),
            ("parse", parse_argument),
        ],
    )
}
