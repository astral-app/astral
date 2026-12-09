use sha1::{Digest, Sha1};

const MAGIC: u32 = 0xfeed_feed;
const PRIVATE_KEY_ENTRY: u32 = 1;
const TRUSTED_CERTIFICATE_ENTRY: u32 = 2;
const DIGEST_SIZE: usize = 20;
const OCTET_STRING: u8 = 0x04;
const SEQUENCE: u8 = 0x30;

pub struct PrivateKeyEntry {
    pub alias: String,
    pub pkcs8: Vec<u8>,
    pub certificates: Vec<Vec<u8>>,
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        if self.bytes.len() < count {
            return Err("the keystore is truncated".into());
        }

        let (taken, rest) = self.bytes.split_at(count);
        self.bytes = rest;

        Ok(taken)
    }

    fn u16(&mut self) -> Result<usize, String> {
        let bytes = self.take(2)?;

        Ok(usize::from(u16::from_be_bytes([bytes[0], bytes[1]])))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let bytes = self.take(4)?;

        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn text(&mut self) -> Result<String, String> {
        let length = self.u16()?;

        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }

    fn block(&mut self) -> Result<&'a [u8], String> {
        let length = self.u32()? as usize;

        self.take(length)
    }

    fn certificate(&mut self) -> Result<Vec<u8>, String> {
        self.text()?;

        Ok(self.block()?.to_vec())
    }
}

fn password_bytes(password: &str) -> Vec<u8> {
    password.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

fn der_content(bytes: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    if *bytes.first()? != tag {
        return None;
    }

    let first = *bytes.get(1)?;

    let (length, header) = if first < 0x80 {
        (usize::from(first), 2)
    } else {
        let count = usize::from(first & 0x7f);
        let length = bytes
            .get(2..2 + count)?
            .iter()
            .fold(0usize, |length, byte| (length << 8) | usize::from(*byte));
        (length, 2 + count)
    };

    Some((
        bytes.get(header..header + length)?,
        bytes.get(header + length..)?,
    ))
}

fn encrypted_key(protected: &[u8]) -> Option<&[u8]> {
    let (info, _) = der_content(protected, SEQUENCE)?;
    let (_, rest) = der_content(info, SEQUENCE)?;
    let (encrypted, _) = der_content(rest, OCTET_STRING)?;

    Some(encrypted)
}

fn recover_key(protected: &[u8], password: &str) -> Result<Vec<u8>, String> {
    let encrypted =
        encrypted_key(protected).ok_or("the keystore key is not an EncryptedPrivateKeyInfo")?;

    if encrypted.len() < DIGEST_SIZE * 2 {
        return Err("the keystore key is too short".into());
    }

    let (salt, rest) = encrypted.split_at(DIGEST_SIZE);
    let (cipher, check) = rest.split_at(rest.len() - DIGEST_SIZE);
    let secret = password_bytes(password);
    let mut digest = salt.to_vec();
    let mut plain = Vec::with_capacity(cipher.len());

    for block in cipher.chunks(DIGEST_SIZE) {
        digest = Sha1::new()
            .chain_update(&secret)
            .chain_update(&digest)
            .finalize()
            .to_vec();
        plain.extend(block.iter().zip(&digest).map(|(byte, key)| byte ^ key));
    }

    let expected = Sha1::new()
        .chain_update(&secret)
        .chain_update(&plain)
        .finalize();

    if expected.as_slice() != check {
        return Err("the keystore password does not unlock the key".into());
    }

    Ok(plain)
}

pub fn private_key(
    keystore: &[u8],
    alias: &str,
    password: &str,
) -> Result<PrivateKeyEntry, String> {
    let mut reader = Reader { bytes: keystore };

    if reader.u32()? != MAGIC {
        return Err("not a Java keystore".into());
    }

    let version = reader.u32()?;
    let count = reader.u32()?;

    for _ in 0..count {
        let kind = reader.u32()?;
        let name = reader.text()?;
        reader.take(8)?;

        match kind {
            PRIVATE_KEY_ENTRY => {
                let protected = reader.block()?;
                let chain = reader.u32()?;
                let certificates = (0..chain)
                    .map(|_| {
                        if version == 1 {
                            reader.block().map(<[u8]>::to_vec)
                        } else {
                            reader.certificate()
                        }
                    })
                    .collect::<Result<Vec<_>, String>>()?;

                if name == alias {
                    return Ok(PrivateKeyEntry {
                        alias: name,
                        pkcs8: recover_key(protected, password)?,
                        certificates,
                    });
                }
            }
            TRUSTED_CERTIFICATE_ENTRY => {
                if version == 1 {
                    reader.block()?;
                } else {
                    reader.certificate()?;
                }
            }
            other => return Err(format!("the keystore has an unknown entry type {other}")),
        }
    }

    Err(format!("the keystore has no private key {alias}"))
}
