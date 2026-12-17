use astral_base::base64::{decode_base64, encode_base64};

const VARINT: u64 = 0;
const FIXED64: u64 = 1;
const BYTES: u64 = 2;
const FIXED32: u64 = 5;

fn varint(bytes: &[u8], at: &mut usize) -> Option<u64> {
    let mut value = 0;

    for shift in (0..64).step_by(7) {
        let byte = *bytes.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7F) << shift;

        if byte & 0x80 == 0 {
            return Some(value);
        }
    }

    None
}

fn fields(bytes: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut found = Vec::new();
    let mut at = 0;

    while at < bytes.len() {
        let start = at;
        let tag = varint(bytes, &mut at)?;

        match tag & 7 {
            VARINT => {
                varint(bytes, &mut at)?;
            }
            FIXED64 => at += 8,
            BYTES => at += usize::try_from(varint(bytes, &mut at)?).ok()?,
            FIXED32 => at += 4,
            _ => return None,
        }

        found.push((tag >> 3, bytes.get(start..at)?));
    }

    Some(found)
}

pub fn merged(stored: &str, patch: &str) -> Option<String> {
    let stored = decode_base64(stored)?;
    let patch = decode_base64(patch)?;
    let changed = fields(&patch)?;
    let mut result: Vec<u8> = fields(&stored)?
        .into_iter()
        .filter(|(number, _)| !changed.iter().any(|(own, _)| own == number))
        .flat_map(|(_, bytes)| bytes.to_vec())
        .collect();
    result.extend_from_slice(&patch);

    Some(encode_base64(&result))
}
