use core::ops::Range;

use crate::crypto::{hex, sha256};

pub const MIN_CHUNK: usize = 2048;
pub const MAX_CHUNK: usize = 32768;
pub const CHUNKED_FROM: usize = 16384;
pub const INDEX_EXTENSION: &str = ".chunks";
pub const CHUNK_FOLDER: &str = "content-chunks";
const BOUNDARY_BITS: u32 = 13;

const SHA256_HEX_LENGTH: usize = 64;

const fn gear_table() -> [u64; 256] {
    let mut table = [0u64; 256];
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut index = 0;

    while index < 256 {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        table[index] = mixed ^ (mixed >> 31);
        index += 1;
    }

    table
}

static GEAR: [u64; 256] = gear_table();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub digest: String,
    pub range: Range<usize>,
}

fn next_boundary(data: &[u8], start: usize) -> usize {
    let limit = data.len().min(start + MAX_CHUNK);

    if limit - start <= MIN_CHUNK {
        return limit;
    }

    let mut hash = 0u64;

    for (offset, byte) in data[start..limit].iter().enumerate() {
        hash = (hash << 1).wrapping_add(GEAR[usize::from(*byte)]);

        if offset + 1 >= MIN_CHUNK && hash >> (64 - BOUNDARY_BITS) == 0 {
            return start + offset + 1;
        }
    }

    limit
}

pub fn chunks(data: &[u8]) -> Vec<Chunk> {
    let mut found = Vec::new();
    let mut start = 0;

    while start < data.len() {
        let end = next_boundary(data, start);
        found.push(Chunk {
            digest: hex(&sha256(&data[start..end])),
            range: start..end,
        });
        start = end;
    }

    found
}

pub fn index(data: &[u8]) -> String {
    chunks(data)
        .into_iter()
        .map(|chunk| format!("{} {}\n", chunk.digest, chunk.range.len()))
        .collect()
}

fn is_digest(text: &str) -> bool {
    text.len() == SHA256_HEX_LENGTH
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn parse_index(text: &str) -> Option<Vec<(String, usize)>> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (digest, length) = line.split_once(' ')?;
            let length = length.parse::<usize>().ok()?;

            (is_digest(digest) && (1..=MAX_CHUNK).contains(&length))
                .then(|| (digest.to_owned(), length))
        })
        .collect()
}
