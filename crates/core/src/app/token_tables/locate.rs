use std::ops::Range;

use super::slots::{Rgba, SlotList};

pub const QUAD: usize = 16;
const WORD: usize = std::mem::size_of::<usize>();
const EXACT: f32 = 0.01;

#[derive(Clone, Debug)]
pub struct Segment {
    pub start: usize,
    pub len: usize,
    pub holds_pointers: bool,
    pub protection: i32,
}

impl Segment {
    fn contains(&self, address: usize, length: usize) -> bool {
        address >= self.start
            && address
                .checked_add(length)
                .is_some_and(|end| end <= self.start + self.len)
    }

    fn words(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        let first = self.start.next_multiple_of(WORD);
        let end = self.start + self.len;
        (first..end.saturating_sub(WORD - 1))
            .step_by(WORD)
            .map(|address| (address, unsafe { std::ptr::read(address as *const usize) }))
    }
}

#[derive(Clone, Debug)]
pub struct Found {
    pub list: usize,
    pub tables: [usize; 4],
    pub region: Range<usize>,
    pub references: Vec<usize>,
}

impl Found {
    pub fn table_size(&self, lists: &[SlotList]) -> usize {
        lists[self.list].len() * QUAD
    }
}

fn channel(value: f32, exact: bool) -> Option<u8> {
    let scaled = value * 255.0;
    let rounded = scaled.round();
    ((0.0..=255.0).contains(&rounded) && (!exact || (scaled - rounded).abs() < EXACT))
        .then_some(rounded as u8)
}

pub fn decode(bytes: &[u8]) -> Option<Rgba> {
    let mut color = [0u8; 4];

    for (index, chunk) in bytes.get(..QUAD)?.as_chunks::<4>().0.iter().enumerate() {
        let value = f32::from_le_bytes(*chunk);

        if !value.is_finite() {
            return None;
        }

        color[index] = channel(value, index < 3)?;
    }

    Some(color)
}

fn readable(segments: &[Segment], address: usize, length: usize) -> Option<&'static [u8]> {
    segments
        .iter()
        .find(|segment| segment.contains(address, length))
        .map(|_| unsafe { std::slice::from_raw_parts(address as *const u8, length) })
}

fn matches(bytes: &[u8], column: &[Rgba]) -> bool {
    bytes
        .as_chunks::<QUAD>()
        .0
        .iter()
        .zip(column)
        .all(|(quad, expected)| decode(quad).as_ref() == Some(expected))
}

fn tables_for(segments: &[Segment], list: &SlotList) -> Option<[usize; 4]> {
    let size = list.len() * QUAD;
    let mut tables: [Option<usize>; 4] = [None; 4];

    for segment in segments.iter().filter(|segment| segment.holds_pointers) {
        for (_, value) in segment.words() {
            if tables.contains(&Some(value)) {
                continue;
            }

            let Some(bytes) = readable(segments, value, size) else {
                continue;
            };

            let Some(first) = decode(bytes) else {
                continue;
            };

            for (base, column) in list.colors.iter().enumerate() {
                if tables[base].is_none() && column[0] == first && matches(bytes, column) {
                    tables[base] = Some(value);
                    break;
                }
            }

            if tables.iter().all(Option::is_some) {
                return Some(tables.map(|table| table.unwrap_or_default()));
            }
        }
    }

    None
}

fn references(segments: &[Segment], region: &Range<usize>) -> Vec<usize> {
    segments
        .iter()
        .filter(|segment| segment.holds_pointers)
        .flat_map(Segment::words)
        .filter(|(_, value)| region.contains(value))
        .map(|(address, _)| address)
        .collect()
}

pub fn locate(segments: &[Segment], lists: &[SlotList]) -> Result<Found, String> {
    if lists.is_empty() {
        return Err("no slot lists are shipped".to_owned());
    }

    for (index, list) in lists
        .iter()
        .enumerate()
        .filter(|(_, list)| !list.is_empty())
    {
        let Some(tables) = tables_for(segments, list) else {
            continue;
        };

        let size = list.len() * QUAD;
        let start = tables.iter().copied().min().unwrap_or_default();
        let end = tables.iter().copied().max().unwrap_or_default() + size;
        let region = start..end;
        let references = references(segments, &region);

        if references.is_empty() {
            return Err(format!(
                "the {} colour tables have no pointers",
                list.source
            ));
        }

        return Ok(Found {
            list: index,
            tables,
            region,
            references,
        });
    }

    let sizes: Vec<String> = lists.iter().map(|list| list.len().to_string()).collect();
    Err(format!(
        "no shipped slot list ({} slots) matches this Discord build's colour tables",
        sizes.join(" or ")
    ))
}
