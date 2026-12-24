use std::collections::BTreeSet;

use astral_tools::screen_ops::{handled_ops, text, unknown_ops};

const BASE: u64 = 0x1_0000_0000;
const CODE: usize = 0x1000;
const DECODER: usize = 0x1010;
const TABLE: usize = 0x2000;
const STARTS: usize = 0x3000;
const LENGTH: usize = 0x3010;
const DEFAULT_WORDS: u16 = 1;

fn put(image: &mut [u8], at: usize, bytes: &[u8]) {
    image[at..at + bytes.len()].copy_from_slice(bytes);
}

fn words(image: &mut [u8], at: usize, words: &[u32]) {
    for (index, word) in words.iter().enumerate() {
        put(image, at + index * 4, &word.to_le_bytes());
    }
}

fn engine(entries: &[u16]) -> Vec<u8> {
    let mut image = vec![0; LENGTH];
    words(
        &mut image,
        0,
        &[0xfeed_facf, 0x0100_000c, 0, 6, 2, 72 + 16, 0, 0],
    );

    words(&mut image, 32, &[0x19, 72]);
    put(&mut image, 40, b"__TEXT");
    put(&mut image, 56, &BASE.to_le_bytes());
    put(&mut image, 64, &(LENGTH as u64).to_le_bytes());
    put(&mut image, 80, &(LENGTH as u64).to_le_bytes());

    words(&mut image, 104, &[0x26, 16, STARTS as u32, 5]);
    put(&mut image, STARTS, &[0x80, 0x20, 0x10, 0x40, 0]);

    let call = 0x9400_0000 | ((DECODER - CODE) / 4) as u32;
    words(&mut image, CODE, &[call, 0xd65f_03c0]);

    let highest = entries.len() as u32 - 1;
    words(
        &mut image,
        DECODER,
        &[
            0x5100_0728,
            0x7100_001f | 8 << 5 | highest << 10,
            0x5400_0008 | 9 << 5,
            0xb000_000c,
            0x9100_018c,
            0x1000_00a9,
            0x7868_798a,
            0x8b0a_0929,
            0xd61f_0120,
            0xd65f_03c0,
            0xd65f_03c0,
            0xd65f_03c0,
        ],
    );

    for (index, entry) in entries.iter().enumerate() {
        put(&mut image, TABLE + index * 2, &entry.to_le_bytes());
    }

    image
}

#[test]
fn the_operations_come_from_the_decoders_jump_table() {
    let mut entries = vec![0; 14];
    entries[10] = DEFAULT_WORDS;
    let handled = handled_ops(&engine(&entries), CODE as u64);
    let expected: BTreeSet<u8> = (1..=14).filter(|op| *op != 11).collect();

    assert_eq!(handled, expected);
}

#[test]
fn an_operation_astral_does_not_know_is_reported() {
    let handled: BTreeSet<u8> = [1, 2, 3, 200].into();

    assert_eq!(unknown_ops(&handled), [200]);
    assert!(text(&handled).contains("200"));
    assert!(text(&BTreeSet::new()).contains("not found"));
}
