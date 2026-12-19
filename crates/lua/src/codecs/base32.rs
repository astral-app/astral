const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const PAD: u8 = b'=';
const BLOCKS: usize = 8;

fn encoded_length(length: usize) -> usize {
    length / 5 * 8 + if length % 5 == 0 { 0 } else { 8 }
}

pub fn encode(data: &[u8], pad: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(encoded_length(data.len()));
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &byte in data {
        buffer = (buffer << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 0x1f) as usize]);
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize]);
    }
    if pad {
        out.resize(encoded_length(data.len()), PAD);
    }
    out
}

fn decode_symbol(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'2'..=b'7' => Some(byte - b'2' + 26),
        _ => None,
    }
}

fn shift(byte: u8, offset: i32) -> u8 {
    if offset < 0 {
        byte >> -offset
    } else {
        ((u32::from(byte) << offset) & 0xff) as u8
    }
}

fn decode_sequence(coded: &[u8], octet_base: usize, out: &mut Vec<u8>) -> bool {
    for block in 0..BLOCKS {
        let offset = 3 - (5 * block as i32) % 8;
        let octet = octet_base + block * 5 / 8;
        let Some(&symbol) = coded.get(block) else {
            return false;
        };
        let Some(value) = decode_symbol(symbol) else {
            return false;
        };
        if out.len() == octet {
            out.push(shift(value, offset));
        } else if let Some(existing) = out.get_mut(octet) {
            *existing |= shift(value, offset);
        }
        if offset < 0 {
            let overflow = shift(value, 8 + offset);
            if overflow != 0 {
                out.push(overflow);
            }
        }
    }
    true
}

pub fn decode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut at, mut octet) = (0, 0);
    while at <= data.len() && decode_sequence(&data[at..], octet, &mut out) {
        at += BLOCKS;
        octet += 5;
    }
    out
}
