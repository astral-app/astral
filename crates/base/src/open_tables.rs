//! Phoenix's constant tables on iOS, which dyld locks right after loading them. A build may ask it to leave them open
//! by giving their segment another name, and the running tweak recognizes such a build by that name.

use std::ops::Range;

const MH_MAGIC_64: u32 = 0xfeed_facf;
const HEADER: usize = 32;
const LC_SEGMENT_64: u32 = 0x19;
const SEGMENT: usize = 72;
const SECTION: usize = 80;
const NAME: usize = 16;
const READ_ONLY_AFTER_LOADING: u32 = 0x10;
const CLOSED: &[u8; NAME] = b"__DATA_CONST\0\0\0\0";
const OPEN: &[u8; NAME] = b"__DATA_ASTRAL\0\0\0";

fn little32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn little64(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn named(data: &[u8], at: usize, name: &[u8; NAME]) -> bool {
    data.get(at..at + NAME) == Some(name.as_slice())
}

/// Where each segment command starts in `header`, which holds at least the load commands.
fn segments(header: &[u8]) -> Option<Vec<usize>> {
    if little32(header, 0)? != MH_MAGIC_64 {
        return None;
    }

    let mut found = Vec::new();
    let mut cursor = HEADER;

    for _ in 0..little32(header, 16)? {
        let size = little32(header, cursor + 4)? as usize;

        if size < 8 || header.len() < cursor.checked_add(size)? {
            return None;
        }

        if little32(header, cursor)? == LC_SEGMENT_64 && size >= SEGMENT {
            found.push(cursor);
        }

        cursor += size;
    }

    Some(found)
}

fn sections(data: &[u8], segment: usize) -> Option<Range<usize>> {
    let count = little32(data, segment + 64)? as usize;
    let room = (little32(data, segment + 4)? as usize - SEGMENT) / SECTION;

    (count <= room).then_some(0..count)
}

/// Renames the table segment and drops the flag that has dyld lock it.
pub fn open(data: &mut [u8]) -> Result<(), String> {
    let segment = segments(data)
        .ok_or("the Phoenix framework is not a readable arm64 Mach-O")?
        .into_iter()
        .find(|&segment| named(data, segment + 8, CLOSED))
        .ok_or("the Phoenix framework has no __DATA_CONST segment to open")?;
    let sections = sections(data, segment).ok_or("the __DATA_CONST segment is malformed")?;
    let flags = little32(data, segment + 68).unwrap_or_default() & !READ_ONLY_AFTER_LOADING;
    data[segment + 8..segment + 8 + NAME].copy_from_slice(OPEN);
    data[segment + 68..segment + 72].copy_from_slice(&flags.to_le_bytes());

    for index in sections {
        let owner = segment + SEGMENT + index * SECTION + NAME;
        data[owner..owner + NAME].copy_from_slice(OPEN);
    }

    Ok(())
}

/// The open tables' place after the start of the image, or nothing for a file as Discord ships it.
pub fn place(header: &[u8]) -> Option<Range<usize>> {
    let segments = segments(header)?;
    let base = segments
        .iter()
        .find(|&&segment| named(header, segment + 8, b"__TEXT\0\0\0\0\0\0\0\0\0\0"))
        .and_then(|&segment| little64(header, segment + 24))?;
    let tables = segments
        .into_iter()
        .find(|&segment| named(header, segment + 8, OPEN))?;
    let start = usize::try_from(little64(header, tables + 24)?.checked_sub(base)?).ok()?;
    let size = usize::try_from(little64(header, tables + 32)?).ok()?;

    Some(start..start.checked_add(size)?)
}
