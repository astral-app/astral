use std::collections::{BTreeSet, HashSet, VecDeque};

use astral_core::wire::tag::Op;

use crate::macho;

const LC_SEGMENT_64: u32 = 0x19;
const LC_FUNCTION_STARTS: u32 = 0x26;
const MAX_CALL_DEPTH: usize = 6;
const LONGEST_FUNCTION: u64 = 0x8000;
const SWITCH_WINDOW: usize = 10;
const FEWEST_OPS: usize = 8;
const BRANCH_REGISTER: u32 = 0xd61f_0000;
const BRANCH_REGISTER_MASK: u32 = 0xffff_fc1f;
const BRANCH_LINK: u32 = 0x9400_0000;
const BRANCH_LINK_MASK: u32 = 0xfc00_0000;

struct Segment {
    address: u64,
    size: u64,
    offset: u64,
}

struct Code<'a> {
    image: &'a [u8],
    text: u64,
    segments: Vec<Segment>,
    starts: Vec<u64>,
}

fn little32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn little64(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

fn signed(value: u32, bits: u32) -> i64 {
    let shift = 64 - bits;

    ((u64::from(value) << shift) as i64) >> shift
}

fn relative(at: u64, words: i64) -> u64 {
    at.wrapping_add_signed(words * 4)
}

fn address_bits(word: u32) -> i64 {
    signed((word >> 5 & 0x7_ffff) << 2 | word >> 29 & 3, 21)
}

fn function_starts(image: &[u8], load: &[u8], text: u64) -> Option<Vec<u64>> {
    let offset = little32(load, 8)? as usize;
    let size = little32(load, 12)? as usize;
    let mut starts = Vec::new();
    let mut address = text;
    let (mut value, mut shift) = (0_u64, 0);

    for byte in image.get(offset..offset.checked_add(size)?)? {
        value |= u64::from(byte & 0x7f).checked_shl(shift).unwrap_or(0);
        shift += 7;

        if byte & 0x80 == 0 {
            if value == 0 {
                break;
            }

            address = address.wrapping_add(value);
            starts.push(address);
            (value, shift) = (0, 0);
        }
    }

    Some(starts)
}

impl<'a> Code<'a> {
    fn read(image: &'a [u8]) -> Option<Self> {
        let file = macho::parse(image).ok()?;
        let mut segments = Vec::new();
        let mut text = 0;

        for load in &file.loads {
            if little32(load, 0)? != LC_SEGMENT_64 {
                continue;
            }

            let segment = Segment {
                address: little64(load, 24)?,
                size: little64(load, 48)?,
                offset: little64(load, 40)?,
            };

            if load.get(8..15)? == b"__TEXT\0" {
                text = segment.address;
            }

            segments.push(segment);
        }

        let starts = file
            .loads
            .iter()
            .find(|load| little32(load, 0) == Some(LC_FUNCTION_STARTS))
            .and_then(|load| function_starts(image, load, text))?;

        Some(Code {
            image,
            text,
            segments,
            starts,
        })
    }

    fn bytes(&self, address: u64, count: usize) -> Option<&'a [u8]> {
        let segment = self
            .segments
            .iter()
            .find(|segment| (segment.address..segment.address + segment.size).contains(&address))?;
        let at = usize::try_from(address - segment.address + segment.offset).ok()?;

        self.image.get(at..at.checked_add(count)?)
    }

    fn function(&self, start: u64) -> Vec<(u64, u32)> {
        let after = self.starts.partition_point(|known| *known <= start);
        let end = self
            .starts
            .get(after)
            .map_or(start, |next| (*next).min(start + LONGEST_FUNCTION));

        (start..end)
            .step_by(4)
            .map_while(|address| Some((address, little32(self.bytes(address, 4)?, 0)?)))
            .collect()
    }
}

/// The operations a jump table handles, if `window` ends in a jump over one byte counted from 1.
fn jump_table(code: &Code, window: &[(u64, u32)]) -> Option<BTreeSet<u8>> {
    let last = |mask: u32, wanted: u32| {
        window
            .iter()
            .rev()
            .find(|(_, word)| word & mask == wanted)
            .copied()
    };
    let (_, first) = last(0xffc0_0000, 0x5100_0000)?;
    let (_, highest) = last(0xffc0_001f, 0x7100_001f)?;
    let (page_at, page) = last(0x9f00_0000, 0x9000_0000)?;
    let (_, page_offset) = last(0xffc0_0000, 0x9100_0000)?;
    let (landing_at, landing) = last(0x9f00_0000, 0x1000_0000)?;
    let (beyond_at, beyond) = last(0xff00_001f, 0x5400_0008)?;
    let wide = last(0xffe0_fc00, 0x7860_7800).is_some();

    if !wide && last(0xffe0_fc00, 0x3860_6800).is_none() {
        return None;
    }

    let first = u8::try_from(first >> 10 & 0xfff).ok()?;
    let highest = u8::try_from(highest >> 10 & 0xfff).ok()?;
    let table = (page_at & !0xfff)
        .wrapping_add_signed(address_bits(page) << 12)
        .wrapping_add(u64::from(page_offset >> 10 & 0xfff));
    let landing = landing_at.wrapping_add_signed(address_bits(landing));
    let otherwise = relative(beyond_at, signed(beyond >> 5 & 0x7_ffff, 19));
    let step = if wide { 2 } else { 1 };
    let entries = code.bytes(table, (usize::from(highest) + 1) * step)?;

    (0..=highest)
        .zip(entries.chunks(step))
        .filter(|(_, entry)| {
            let jump = entry
                .iter()
                .rev()
                .fold(0_u64, |value, byte| value << 8 | u64::from(*byte));

            landing + jump * 4 != otherwise
        })
        .map(|(index, _)| first.checked_add(index))
        .collect()
}

fn switches(code: &Code, body: &[(u64, u32)]) -> Vec<BTreeSet<u8>> {
    body.iter()
        .enumerate()
        .filter(|(_, (_, word))| word & BRANCH_REGISTER_MASK == BRANCH_REGISTER)
        .filter_map(|(at, _)| jump_table(code, &body[at.saturating_sub(SWITCH_WINDOW)..at]))
        .collect()
}

fn calls(body: &[(u64, u32)]) -> impl Iterator<Item = u64> {
    body.iter()
        .filter(|(_, word)| word & BRANCH_LINK_MASK == BRANCH_LINK)
        .map(|(at, word)| relative(*at, signed(word & 0x3ff_ffff, 26)))
}

/// The screen update operations Discord's own decoder handles. Found from the function that
/// receives the updates: the nearest function it calls that jumps by an operation.
pub fn handled_ops(phoenix: &[u8], ops_arrived: u64) -> BTreeSet<u8> {
    let Some(code) = Code::read(phoenix).filter(|_| ops_arrived != 0) else {
        return BTreeSet::new();
    };

    let first = code.text + ops_arrived;
    let mut seen = HashSet::from([first]);
    let mut pending = VecDeque::from([(first, 0)]);

    while let Some((start, depth)) = pending.pop_front() {
        let body = code.function(start);

        if let Some(ops) = switches(&code, &body)
            .into_iter()
            .find(|ops| ops.first() == Some(&(Op::Create as u8)) && ops.len() >= FEWEST_OPS)
        {
            return ops;
        }

        if depth < MAX_CALL_DEPTH {
            pending.extend(
                calls(&body)
                    .filter(|callee| seen.insert(*callee))
                    .map(|callee| (callee, depth + 1)),
            );
        }
    }

    BTreeSet::new()
}

pub fn unknown_ops(handled: &BTreeSet<u8>) -> Vec<u8> {
    handled
        .iter()
        .copied()
        .filter(|op| Op::parse(*op).is_none())
        .collect()
}

pub fn text(handled: &BTreeSet<u8>) -> String {
    let list = |ops: &[u8]| ops.iter().map(u8::to_string).collect::<Vec<_>>().join(", ");

    if handled.is_empty() {
        return "**not found**: astral can't tell which screen updates this build sends".to_owned();
    }

    let unknown = unknown_ops(handled);

    if unknown.is_empty() {
        format!("{} operations, all known", handled.len())
    } else {
        format!("**astral doesn't know operation {}**", list(&unknown))
    }
}
