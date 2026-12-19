use sha2::Digest;

pub use crate::constexpr::Value;

fn hmac_with<D: Digest>(key: &[u8], data: &[u8], block: usize) -> Vec<u8> {
    let mut padded = if key.len() > block {
        D::digest(key).to_vec()
    } else {
        key.to_vec()
    };
    padded.resize(block, 0);
    let inner: Vec<u8> = padded.iter().map(|byte| byte ^ 0x36).collect();
    let outer: Vec<u8> = padded.iter().map(|byte| byte ^ 0x5c).collect();
    let mut first = D::new();
    first.update(&inner);
    first.update(data);
    let mut second = D::new();
    second.update(&outer);
    second.update(first.finalize());
    second.finalize().to_vec()
}

pub fn hmac(algorithm: &[u8], key: &[u8], data: &[u8]) -> Option<Vec<u8>> {
    match algorithm {
        b"sha1" => Some(hmac_with::<sha1::Sha1>(key, data, 64)),
        b"sha256" => Some(hmac_with::<sha2::Sha256>(key, data, 64)),
        b"sha384" => Some(hmac_with::<sha2::Sha384>(key, data, 128)),
        b"sha512" => Some(hmac_with::<sha2::Sha512>(key, data, 128)),
        _ => None,
    }
}

pub fn hex(bytes: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|byte| {
            [
                DIGITS[usize::from(byte >> 4)],
                DIGITS[usize::from(byte & 15)],
            ]
        })
        .collect()
}

pub fn adler32(data: &[u8]) -> u32 {
    const MODULUS: u32 = 65521;
    let (low, high) = data.iter().fold((1u32, 0u32), |(low, high), &byte| {
        let low = (low + u32::from(byte)) % MODULUS;
        (low, (high + low) % MODULUS)
    });
    (high << 16) | low
}

fn until_nul(data: &[u8]) -> &[u8] {
    data.split(|&byte| byte == 0).next().unwrap_or_default()
}

pub fn djb2(data: &[u8]) -> u64 {
    until_nul(data).iter().fold(5381u64, |hash, &byte| {
        (hash << 5)
            .wrapping_add(hash)
            .wrapping_add(byte as i8 as i64 as u64)
    })
}

pub fn sdbm(data: &[u8]) -> u64 {
    until_nul(data).iter().fold(0u64, |hash, &byte| {
        (byte as i8 as i64 as u64)
            .wrapping_add(hash << 6)
            .wrapping_add(hash << 16)
            .wrapping_sub(hash)
    })
}

pub fn times33(data: &[u8]) -> u64 {
    data.iter().fold(0u64, |hash, &byte| {
        hash.wrapping_mul(33) ^ (byte as i8 as i64 as u64)
    })
}

pub fn constant(name: &[u8], arguments: &[Value]) -> crate::constexpr::Outcome {
    crate::constexpr::call(Some(b"crypto"), name, arguments)
}
