pub struct Url<'a> {
    pub scheme: &'a str,
    pub host: String,
    pub path: &'a str,
    pub search: &'a str,
    pub hash: &'a str,
}

fn split_at_first<'a>(text: &'a str, markers: &[char]) -> (&'a str, &'a str) {
    text.find(markers)
        .map_or((text, ""), |index| text.split_at(index))
}

pub fn parse(text: &str) -> Option<Url<'_>> {
    let (scheme, rest) = text.split_once("://")?;
    let (authority, rest) = split_at_first(rest, &['/', '?', '#']);
    let (before_hash, hash) = split_at_first(rest, &['#']);
    let (path, search) = split_at_first(before_hash, &['?']);
    let host_and_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host_and_port
        .split_once(':')
        .map_or(host_and_port, |(host, _)| host);

    if host.is_empty() {
        return None;
    }

    Some(Url {
        scheme,
        host: host.to_ascii_lowercase(),
        path: if path.is_empty() { "/" } else { path },
        search: if search == "?" { "" } else { search },
        hash: if hash == "#" { "" } else { hash },
    })
}

const FORM_SAFE: &[u8] = b"*-._";

pub fn form_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());

    for byte in text.bytes() {
        match byte {
            b' ' => encoded.push('+'),
            _ if byte.is_ascii_alphanumeric() || FORM_SAFE.contains(&byte) => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }

    encoded
}

pub fn component_encode(text: &str) -> String {
    const UNRESERVED: &[u8] = b"-_.!~*'()";
    let mut encoded = String::with_capacity(text.len());

    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || UNRESERVED.contains(&byte) {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }

    encoded
}

fn hex_value(byte: u8) -> Option<u8> {
    (byte as char)
        .to_digit(16)
        .and_then(|digit| u8::try_from(digit).ok())
}

fn percent_byte(bytes: &[u8], index: usize) -> Option<u8> {
    let high = hex_value(*bytes.get(index + 1)?)?;
    let low = hex_value(*bytes.get(index + 2)?)?;
    Some(high * 16 + low)
}

pub fn form_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => decoded.push(b' '),
            b'%' if let Some(byte) = percent_byte(bytes, index) => {
                decoded.push(byte);
                index += 2;
            }
            byte => decoded.push(byte),
        }

        index += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

pub fn fragment_parameter(hash: &str, name: &str) -> Option<String> {
    hash.trim_start_matches('#').split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (form_decode(key) == name).then(|| form_decode(value))
    })
}
