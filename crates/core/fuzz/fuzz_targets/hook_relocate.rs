#![no_main]

use libfuzzer_sys::fuzz_target;

const ADDRESS_BYTES: usize = 8;

fn address(data: &[u8]) -> u64 {
    let mut bytes = [0u8; ADDRESS_BYTES];
    let length = data.len().min(ADDRESS_BYTES);
    bytes[..length].copy_from_slice(&data[..length]);
    u64::from_le_bytes(bytes)
}

fuzz_target!(|data: &[u8]| {
    let from = address(data);
    let to = address(data.get(ADDRESS_BYTES..).unwrap_or_default());
    let code = data.get(ADDRESS_BYTES * 2..).unwrap_or_default();
    let _ = astral_hook::x86::relocate(code, from, to);

    let words: Vec<u32> = code
        .chunks_exact(4)
        .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
        .collect();
    let _ = astral_hook::arm64::relocate(&words, from & !3);
});
