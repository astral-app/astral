/// Follows the blocks of a zstd stream (RFC 8878, section 3.1.1) without unpacking them.
const MAGIC: [u8; 4] = 0xFD2F_B528_u32.to_le_bytes();

const MAGIC_LENGTH: usize = MAGIC.len();
const DESCRIPTOR_LENGTH: usize = 1;
const BLOCK_HEADER_LENGTH: usize = 3;
const CHECKSUM_LENGTH: usize = 4;
const SINGLE_SEGMENT: u8 = 0x20;
const CHECKSUM: u8 = 0x04;
const DICTIONARY_ID: u8 = 0x03;
const DICTIONARY_ID_LENGTHS: [usize; 4] = [0, 1, 2, 4];
const CONTENT_SIZE_LENGTHS: [usize; 4] = [0, 2, 4, 8];
const RAW_BLOCK: usize = 0;
const RUN_BLOCK: usize = 1;
const RESERVED_BLOCK: usize = 3;
const LARGEST_BLOCK: usize = 128 * 1024;
const SMALLEST_WINDOW_LOG: u8 = 10;
const LARGEST_BLOCK_WINDOW: u8 = (LARGEST_BLOCK.ilog2() as u8 - SMALLEST_WINDOW_LOG) << 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open {
    largest_block: usize,
    checksum: bool,
}

/// A place between two blocks, where a stream can go on with other blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Boundary {
    open: Option<Open>,
}

fn byte(bytes: &[u8], at: usize) -> Option<usize> {
    bytes.get(at).copied().map(usize::from)
}

fn little_endian(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rev()
        .fold(0, |value, byte| (value << 8) | usize::from(*byte))
}

fn window_size(descriptor: usize) -> usize {
    let base = 1_usize << (usize::from(SMALLEST_WINDOW_LOG) + (descriptor >> 3));

    base + base / 8 * (descriptor & 7)
}

fn frame_header(bytes: &[u8]) -> Option<(Open, usize)> {
    if !bytes.starts_with(&MAGIC) {
        return None;
    }

    let descriptor = *bytes.get(MAGIC_LENGTH)?;
    let single = descriptor & SINGLE_SEGMENT != 0;
    let window_at = MAGIC_LENGTH + DESCRIPTOR_LENGTH;
    let dictionary_at = window_at + usize::from(!single);
    let size_at = dictionary_at + DICTIONARY_ID_LENGTHS[usize::from(descriptor & DICTIONARY_ID)];
    let size_code = usize::from(descriptor >> 6);
    let size_length = CONTENT_SIZE_LENGTHS[size_code].max(usize::from(single));
    let blocks_at = size_at + size_length;
    let content_size = bytes.get(size_at..blocks_at)?;

    let window = if single {
        let offset = if size_length == 2 { 256 } else { 0 };
        little_endian(content_size).saturating_add(offset)
    } else {
        window_size(byte(bytes, window_at)?)
    };

    Some((
        Open {
            largest_block: window.min(LARGEST_BLOCK),
            checksum: descriptor & CHECKSUM != 0,
        },
        blocks_at,
    ))
}

impl Boundary {
    /// The boundary at the end of `bytes`, or `None` when they stop inside a block or are not zstd.
    pub fn after(self, bytes: &[u8]) -> Option<Boundary> {
        let mut open = self.open;
        let mut at = 0;

        while at < bytes.len() {
            let Some(frame) = open else {
                let (started, length) = frame_header(&bytes[at..])?;
                open = Some(started);
                at += length;
                continue;
            };

            let header = little_endian(bytes.get(at..at + BLOCK_HEADER_LENGTH)?);
            let (last, kind, size) = (header & 1, (header >> 1) & 3, header >> 3);

            if kind == RESERVED_BLOCK {
                return None;
            }

            at += BLOCK_HEADER_LENGTH + if kind == RUN_BLOCK { 1 } else { size };

            if last == 1 {
                at += if frame.checksum { CHECKSUM_LENGTH } else { 0 };
                open = None;
            }
        }

        (at == bytes.len()).then_some(Boundary { open })
    }

    /// `text` as unpacked blocks that go on from here, and the boundary behind them.
    pub fn plain(self, text: &[u8]) -> (Vec<u8>, Boundary) {
        let mut out = Vec::with_capacity(text.len() + MAGIC_LENGTH * 4);

        let open = self.open.unwrap_or_else(|| {
            out.extend(MAGIC);
            out.extend([0, LARGEST_BLOCK_WINDOW]);

            Open {
                largest_block: LARGEST_BLOCK,
                checksum: false,
            }
        });

        for block in text.chunks(open.largest_block.max(1)) {
            let header = (block.len() << 3) | (RAW_BLOCK << 1);
            out.extend(&header.to_le_bytes()[..BLOCK_HEADER_LENGTH]);
            out.extend(block);
        }

        (out, Boundary { open: Some(open) })
    }
}
