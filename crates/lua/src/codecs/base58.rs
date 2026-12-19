const ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const RADIX: u32 = 58;
const INVALID: u32 = 0xff;
const BITS_PER_SYMBOL: f32 = 6.0;
const SYMBOLS_PER_BYTE: f32 = 2.0;

fn divide(number: &mut Vec<u8>, divisor: u32) -> u32 {
    let mut remainder = 0u32;
    for digit in number.iter_mut() {
        let value = (remainder << 8) | u32::from(*digit);
        *digit = (value / divisor) as u8;
        remainder = value % divisor;
    }
    let leading = number.iter().take_while(|&&digit| digit == 0).count();
    number.drain(..leading);
    remainder
}

fn multiply_add(number: &mut Vec<u8>, factor: u32, addend: u32) {
    let mut carry = addend;
    for digit in number.iter_mut().rev() {
        let value = u32::from(*digit) * factor + carry;
        *digit = value as u8;
        carry = value >> 8;
    }
    while carry != 0 {
        number.insert(0, carry as u8);
        carry >>= 8;
    }
}

pub fn encode(data: &[u8]) -> Vec<u8> {
    let leading = data.iter().take_while(|&&byte| byte == 0).count();
    let mut number = data[leading..].to_vec();
    let mut out = Vec::new();
    while !number.is_empty() {
        out.push(ALPHABET[divide(&mut number, RADIX) as usize]);
    }
    out.reverse();
    out
}

fn padded_length(length: usize) -> usize {
    ((length as f32 * SYMBOLS_PER_BYTE * BITS_PER_SYMBOL) / 8.0).ceil() as usize
}

pub fn encode_with_padding(data: &[u8]) -> Vec<u8> {
    let encoded = encode(data);
    let length = padded_length(data.len());
    let mut out = vec![ALPHABET[0]; length.saturating_sub(encoded.len())];
    out.extend_from_slice(&encoded);
    out
}

pub fn decode(data: &[u8]) -> Vec<u8> {
    let mut number = Vec::new();
    for &byte in data {
        let value = ALPHABET
            .iter()
            .position(|&symbol| symbol == byte)
            .map_or(INVALID, |index| index as u32);
        multiply_add(&mut number, RADIX, value);
    }
    let leading = number.iter().take_while(|&&digit| digit == 0).count();
    number.drain(..leading);
    number
}
