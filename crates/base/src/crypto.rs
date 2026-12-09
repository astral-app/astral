use core::ffi::c_char;

use crate::bridge::{AstralRustString, bytes};

const BLOCK_BYTES: usize = 64;
const LENGTH_OFFSET: usize = BLOCK_BYTES - 8;

const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const INITIAL_STATE: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut words = [0u32; 64];

    for (word, chunk) in words.iter_mut().zip(block.as_chunks::<4>().0) {
        *word = u32::from_be_bytes(*chunk);
    }

    for index in 16..64 {
        let low = words[index - 15].rotate_right(7)
            ^ words[index - 15].rotate_right(18)
            ^ (words[index - 15] >> 3);
        let high = words[index - 2].rotate_right(17)
            ^ words[index - 2].rotate_right(19)
            ^ (words[index - 2] >> 10);
        words[index] = words[index - 16]
            .wrapping_add(low)
            .wrapping_add(words[index - 7])
            .wrapping_add(high);
    }

    let [
        mut word_a,
        mut word_b,
        mut word_c,
        mut word_d,
        mut word_e,
        mut word_f,
        mut word_g,
        mut word_h,
    ] = *state;

    for index in 0..64 {
        let choice = (word_e & word_f) ^ (!word_e & word_g);
        let sum = word_e.rotate_right(6) ^ word_e.rotate_right(11) ^ word_e.rotate_right(25);
        let first = word_h
            .wrapping_add(sum)
            .wrapping_add(choice)
            .wrapping_add(ROUND_CONSTANTS[index])
            .wrapping_add(words[index]);
        let majority = (word_a & word_b) ^ (word_a & word_c) ^ (word_b & word_c);
        let second = (word_a.rotate_right(2) ^ word_a.rotate_right(13) ^ word_a.rotate_right(22))
            .wrapping_add(majority);
        word_h = word_g;
        word_g = word_f;
        word_f = word_e;
        word_e = word_d.wrapping_add(first);
        word_d = word_c;
        word_c = word_b;
        word_b = word_a;
        word_a = first.wrapping_add(second);
    }

    for (slot, value) in state.iter_mut().zip([
        word_a, word_b, word_c, word_d, word_e, word_f, word_g, word_h,
    ]) {
        *slot = slot.wrapping_add(value);
    }
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = INITIAL_STATE;
    let mut padded = data.to_vec();
    padded.push(0x80);

    while padded.len() % BLOCK_BYTES != LENGTH_OFFSET {
        padded.push(0);
    }

    padded.extend_from_slice(&((data.len() as u64).wrapping_mul(8)).to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        compress(&mut state, block);
    }

    let mut digest = [0u8; 32];

    for (chunk, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *chunk = word.to_be_bytes();
    }

    digest
}

pub fn hex(data: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(data.len() * 2);

    for byte in data {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 15)] as char);
    }

    text
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_sha256(data: *const c_char, length: usize) -> AstralRustString {
    AstralRustString::new(sha256(bytes(data, length)).to_vec())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_hex(data: *const c_char, length: usize) -> AstralRustString {
    AstralRustString::new(hex(bytes(data, length)).into_bytes())
}
