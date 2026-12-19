const STANDARD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const INVALID: u32 = 64;
const PAD: u8 = b'=';

fn encode_with(data: &[u8], pad: bool, table: &[u8; 64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4);
    let symbol = |index: u8| table[usize::from(index & 0x3f)];
    let (chunks, remainder) = data.as_chunks::<3>();
    for chunk in chunks {
        out.push(symbol(chunk[0] >> 2));
        out.push(symbol(((chunk[0] & 0x3) << 4) | (chunk[1] >> 4)));
        out.push(symbol(((chunk[1] & 0xf) << 2) | (chunk[2] >> 6)));
        out.push(symbol(chunk[2]));
    }
    match remainder {
        [first] => {
            out.push(symbol(first >> 2));
            out.push(symbol((first & 0x3) << 4));
            if pad {
                out.extend_from_slice(&[PAD, PAD]);
            }
        }
        [first, second] => {
            out.push(symbol(first >> 2));
            out.push(symbol(((first & 0x3) << 4) | (second >> 4)));
            out.push(symbol((second & 0xf) << 2));
            if pad {
                out.push(PAD);
            }
        }
        _ => {}
    }
    out
}

fn decode_value(byte: u8, table: &[u8; 64]) -> u32 {
    table
        .iter()
        .position(|&symbol| symbol == byte)
        .map_or(INVALID, |index| index as u32)
}

fn decode_with(data: &[u8], table: &[u8; 64]) -> Vec<u8> {
    let mut size = data.len();
    while size != 0 && data[size - 1] == PAD {
        size -= 1;
    }
    let data = &data[..size];
    let value = |at: usize| data.get(at).map_or(0, |&byte| decode_value(byte, table));
    let mut out = Vec::with_capacity(size / 4 * 3 + 2);
    let aligned = size / 4 * 4;
    for at in (0..aligned).step_by(4) {
        let triple =
            (value(at) << 18) + (value(at + 1) << 12) + (value(at + 2) << 6) + value(at + 3);
        out.extend_from_slice(&[(triple >> 16) as u8, (triple >> 8) as u8, triple as u8]);
    }
    let remainder = size % 4;
    if remainder != 0 {
        let extra = (remainder - 1) + usize::from(remainder == 1);
        let triple =
            (value(aligned) << 18) + (value(aligned + 1) << 12) + (value(aligned + 2) << 6);
        out.extend_from_slice(&[(triple >> 16) as u8, (triple >> 8) as u8][..extra]);
    }
    out
}

pub fn encode(data: &[u8], pad: bool) -> Vec<u8> {
    encode_with(data, pad, STANDARD)
}

pub fn url_encode(data: &[u8], pad: bool) -> Vec<u8> {
    encode_with(data, pad, URL)
}

pub fn decode(data: &[u8]) -> Vec<u8> {
    decode_with(data, STANDARD)
}

pub fn url_decode(data: &[u8]) -> Vec<u8> {
    decode_with(data, URL)
}
