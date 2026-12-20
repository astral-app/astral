use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};

use crate::support::base64::{decode_base64, encode_base64};

const KEY_FILE: &str = "backup-signing.p8";
const SIGNATURE_TABLE: &str = "\n[signature]\n";

#[derive(Debug, PartialEq, Eq)]
pub enum Checked {
    Signed { key: String },
    Unsigned,
    Changed,
}

pub fn signing_key(state: &Path) -> Option<Vec<u8>> {
    let path = state.join(KEY_FILE);

    if let Ok(existing) = std::fs::read(&path)
        && Ed25519KeyPair::from_pkcs8(&existing).is_ok()
    {
        return Some(existing);
    }

    let generated = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).ok()?;
    let document = generated.as_ref().to_vec();
    std::fs::write(&path, &document).ok()?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }

    Some(document)
}

pub fn sign(body: &str, pkcs8: &[u8]) -> Option<String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8).ok()?;
    let body = body.trim_end();
    let signature = pair.sign(body.as_bytes());

    Some(format!(
        "{body}\n{SIGNATURE_TABLE}key = \"{}\"\nvalue = \"{}\"\n",
        encode_base64(pair.public_key().as_ref()),
        encode_base64(signature.as_ref()),
    ))
}

fn field<'a>(table: &'a str, name: &str) -> Option<&'a str> {
    table.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == name).then(|| value.trim().trim_matches('"'))
    })
}

pub fn check(contents: &str) -> Checked {
    let Some(split) = contents.rfind(SIGNATURE_TABLE) else {
        return Checked::Unsigned;
    };

    let body = contents[..split].trim_end();
    let table = &contents[split + SIGNATURE_TABLE.len()..];
    let decoded = |name: &str| field(table, name).and_then(decode_base64);

    let (Some(key), Some(signature)) = (decoded("key"), decoded("value")) else {
        return Checked::Changed;
    };

    match UnparsedPublicKey::new(&ED25519, &key).verify(body.as_bytes(), &signature) {
        Ok(()) => Checked::Signed {
            key: encode_base64(&key),
        },
        Err(_) => Checked::Changed,
    }
}
