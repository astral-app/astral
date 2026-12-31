const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_SIZE_AT: usize = 16;
const GIF_SIZE_AT: usize = 6;
const WEBP_CHUNK_AT: usize = 12;
const WEBP_DATA_AT: usize = 20;
const LOSSLESS_MARK: usize = 1;
const LOSSY_SIZE_AT: usize = 6;
const EXTENDED_SIZE_AT: usize = 4;
const WEBP_SIDE: u32 = 0x3fff;
const LOSSLESS_BITS: u32 = 14;
const JPEG: &[u8] = &[0xff, 0xd8];

fn big(bytes: &[u8], at: usize, length: usize) -> Option<u32> {
    let part = bytes.get(at..at + length)?;

    Some(
        part.iter()
            .fold(0, |sum, byte| (sum << 8) | u32::from(*byte)),
    )
}

fn little(bytes: &[u8], at: usize, length: usize) -> Option<u32> {
    let part = bytes.get(at..at + length)?;

    Some(
        part.iter()
            .rev()
            .fold(0, |sum, byte| (sum << 8) | u32::from(*byte)),
    )
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = JPEG.len();

    loop {
        while bytes.get(at) == Some(&0xff) && bytes.get(at + 1) == Some(&0xff) {
            at += 1;
        }

        let marker = *bytes.get(at + 1)?;
        let is_frame = matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc);

        if is_frame {
            return Some((big(bytes, at + 7, 2)?, big(bytes, at + 5, 2)?));
        }

        at += 2 + usize::try_from(big(bytes, at + 2, 2)?).ok()?;
    }
}

fn webp_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let data = bytes.get(WEBP_DATA_AT..)?;

    match bytes.get(WEBP_CHUNK_AT..WEBP_CHUNK_AT + 4)? {
        b"VP8X" => Some((
            little(data, EXTENDED_SIZE_AT, 3)? + 1,
            little(data, EXTENDED_SIZE_AT + 3, 3)? + 1,
        )),
        b"VP8L" => {
            let sides = little(data, LOSSLESS_MARK, 4)?;

            Some((
                (sides & WEBP_SIDE) + 1,
                ((sides >> LOSSLESS_BITS) & WEBP_SIDE) + 1,
            ))
        }
        b"VP8 " => Some((
            little(data, LOSSY_SIZE_AT, 2)? & WEBP_SIDE,
            little(data, LOSSY_SIZE_AT + 2, 2)? & WEBP_SIDE,
        )),
        _ => None,
    }
}

/// The width and height a PNG, GIF, JPEG or WebP file says it has.
pub(crate) fn picture_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let size = if bytes.starts_with(PNG) {
        (big(bytes, PNG_SIZE_AT, 4)?, big(bytes, PNG_SIZE_AT + 4, 4)?)
    } else if bytes.starts_with(b"GIF8") {
        (
            little(bytes, GIF_SIZE_AT, 2)?,
            little(bytes, GIF_SIZE_AT + 2, 2)?,
        )
    } else if bytes.starts_with(JPEG) {
        jpeg_size(bytes)?
    } else if bytes.starts_with(b"RIFF") {
        webp_size(bytes)?
    } else {
        return None;
    };

    (size.0 > 0 && size.1 > 0).then_some(size)
}
