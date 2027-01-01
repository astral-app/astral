use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::json;

const PKCS8: &str = "-----BEGIN PRIVATE KEY-----";
const SEQUENCE: u8 = 0x30;
const OCTETS: u8 = 0x04;
const LONGEST_SHORT: usize = 0x7F;
const LONG: u8 = 0x80;

/// Version 0, then the name of RSA without parameters.
const RSA: [u8; 18] = [
    0x02, 0x01, 0x00, 0x30, 0x0D, 0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01,
    0x05, 0x00,
];

const LEEWAY_SECONDS: i64 = 60;
const LIFE_SECONDS: i64 = 540;

fn element(tag: u8, content: &[u8]) -> Vec<u8> {
    let length = content.len().to_be_bytes();
    let significant = &length[length.iter().take_while(|byte| **byte == 0).count()..];
    let mut out = vec![tag];

    if content.len() > LONGEST_SHORT {
        out.push(LONG | significant.len() as u8);
        out.extend_from_slice(significant);
    } else {
        out.push(content.len() as u8);
    }

    out.extend_from_slice(content);

    out
}

/// Reads the key file GitHub hands out into the form the runtime imports.
pub fn pkcs8(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("-----"))
        .collect();
    let der = STANDARD.decode(body).ok().filter(|der| !der.is_empty())?;

    if pem.contains(PKCS8) {
        return Some(der);
    }

    Some(element(
        SEQUENCE,
        &[&RSA[..], &element(OCTETS, &der)].concat(),
    ))
}

/// What an app signs to say who it is, for nine minutes.
pub fn claim(app: &str, now: i64) -> String {
    let part = |value: serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());

    format!(
        "{}.{}",
        part(json!({ "alg": "RS256", "typ": "JWT" })),
        part(json!({ "iss": app, "iat": now - LEEWAY_SECONDS, "exp": now + LIFE_SECONDS }))
    )
}

pub fn token(claim: &str, signature: &[u8]) -> String {
    format!("{claim}.{}", URL_SAFE_NO_PAD.encode(signature))
}
