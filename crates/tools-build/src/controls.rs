use std::collections::{BTreeMap, BTreeSet};

const SEGMENT_64: u32 = 0x19;
const HEADER: usize = 32;
const SEGMENT: usize = 72;
const SECTION: usize = 80;
const ADDRESS_WINDOW: usize = 6;
const LENGTH_WINDOW: usize = 8;
const POINTER_MASK: u64 = 0xf_ffff_ffff;
const PAGE_ADDRESS: [u32; 2] = [0x9f00_0000, 0x9000_0000];
const ADD_OFFSET: [u32; 2] = [0xffc0_0000, 0x9100_0000];
const MOVE_NUMBER: [u32; 2] = [0x7fe0_0000, 0x5280_0000];
const FORMAT_END: u8 = 0xc0;
const AREAS: [&str; 18] = [
    "channel",
    "channels",
    "composer",
    "dm",
    "expression",
    "forum",
    "friends",
    "guild",
    "inbox",
    "launch_pad",
    "message",
    "navigation",
    "search",
    "settings",
    "share",
    "threads",
    "voice",
    "you",
];
const STORED: [&str; 9] = [
    "inbox.current_tab",
    "inbox.viewed_tutorial",
    "settings.frecency",
    "settings.local_appearance",
    "settings.local_text",
    "settings.pending",
    "settings.pending_frecency",
    "settings.preloaded",
    "voice.host_strings",
];

struct Image<'a> {
    data: &'a [u8],
    segments: Vec<[u64; 4]>,
    text: (u64, usize),
    base: u64,
}

fn is_kind(instruction: u32, [mask, kind]: [u32; 2]) -> bool {
    instruction & mask == kind
}

fn word(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn long(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

impl<'a> Image<'a> {
    fn read(data: &'a [u8]) -> Option<Self> {
        let (mut offset, mut segments, mut text) = (HEADER, Vec::new(), (0, 0));

        for _ in 0..word(data, 16)? {
            if word(data, offset)? == SEGMENT_64 {
                let mut segment = [0; 4];

                for (index, field) in segment.iter_mut().enumerate() {
                    *field = long(data, offset + 24 + index * 8)?;
                }

                segments.push(segment);

                for index in 0..word(data, offset + 64)? as usize {
                    let section = offset + SEGMENT + index * SECTION;

                    if data.get(section..section + 7)? == b"__text\0" {
                        text = (
                            long(data, section + 32)?,
                            usize::try_from(long(data, section + 40)? / 4).ok()?,
                        );
                    }
                }
            }

            offset += word(data, offset + 4)? as usize;
        }

        let base = segments
            .iter()
            .find(|[_, _, file, size]| *file == 0 && *size > 0)?[0];

        Some(Self {
            data,
            segments,
            text,
            base,
        })
    }

    fn offset(&self, address: u64) -> Option<usize> {
        self.segments
            .iter()
            .find(|[start, _, _, size]| address >= *start && address - start < *size)
            .and_then(|[start, _, file, _]| usize::try_from(file + address - start).ok())
    }

    fn loads(&self) -> Vec<(u64, usize)> {
        let mut loads = Vec::new();
        let Some(start) = self.offset(self.text.0) else {
            return loads;
        };
        let count = self.text.1;
        let instruction = |index: usize| word(self.data, start + index * 4).unwrap_or_default();

        for index in 0..count {
            let page = instruction(index);

            if !is_kind(page, PAGE_ADDRESS) {
                continue;
            }

            let pages = (((page >> 5) & 0x7_ffff) << 2 | (page >> 29) & 3) << 11;
            let distance = i64::from(pages as i32 >> 11) << 12;
            let here = self.text.0 + index as u64 * 4;
            let Some(added) = (index + 1..count.min(index + ADDRESS_WINDOW)).find(|next| {
                let next = instruction(*next);
                is_kind(next, ADD_OFFSET) && (next >> 5) & 31 == page & 31
            }) else {
                continue;
            };
            let address = (here & !0xfff).wrapping_add_signed(distance)
                + u64::from((instruction(added) >> 10) & 0xfff);
            loads.push((address, 0));
            loads.extend(
                (added.saturating_sub(LENGTH_WINDOW)..count.min(added + LENGTH_WINDOW + 1))
                    .map(instruction)
                    .filter(|near| is_kind(*near, MOVE_NUMBER))
                    .map(|near| (address, ((near >> 5) & 0xffff) as usize)),
            );
        }

        loads
    }

    fn slices(&self) -> Vec<(u64, usize)> {
        self.segments
            .iter()
            .filter_map(|[_, _, file, size]| {
                let start = usize::try_from(*file).ok()?;
                self.data.get(start..start + usize::try_from(*size).ok()?)
            })
            .flat_map(|bytes| {
                bytes.windows(16).step_by(8).filter_map(|pair| {
                    let length = long(pair, 8).filter(|length| *length < 64)?;
                    Some((
                        (long(pair, 0)? & POINTER_MASK) + self.base,
                        usize::try_from(length).ok()?,
                    ))
                })
            })
            .collect()
    }
}

pub fn is_control(name: &str) -> bool {
    let Some((area, rest)) = name.split_once('.') else {
        return false;
    };

    AREAS.contains(&area)
        && !rest.contains(&format!("{area}."))
        && !STORED.contains(&name)
        && !name.contains("..")
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || b"._-:".contains(&byte))
}

fn patterns(data: &[u8]) -> impl Iterator<Item = String> + '_ {
    data.iter()
        .enumerate()
        .filter(|(_, byte)| **byte == FORMAT_END)
        .filter_map(|(end, _)| {
            (4..64).find_map(|length| {
                let start = end.checked_sub(length)?;
                (usize::from(*data.get(start.checked_sub(1)?)?) == length)
                    .then(|| std::str::from_utf8(data.get(start..end)?).ok())
                    .flatten()
                    .filter(|name| name.ends_with(':') && is_control(name))
                    .map(str::to_owned)
            })
        })
}

pub fn named_controls(phoenix: &[u8]) -> Vec<String> {
    let Some(image) = Image::read(phoenix) else {
        return Vec::new();
    };
    let mut strings = image.loads();
    strings.extend(image.slices());
    let starts: BTreeSet<u64> = strings.iter().map(|(address, _)| *address).collect();
    let named: BTreeMap<u64, String> = strings
        .iter()
        .filter_map(|(address, length)| {
            let start = image.offset(*address)?;
            let name = std::str::from_utf8(phoenix.get(start..start + length)?).ok()?;
            let ends = starts.contains(&(address + *length as u64))
                || phoenix.get(start + length) == Some(&0);

            (ends && is_control(name)).then(|| (*address, name.to_owned()))
        })
        .collect();
    let unmeasured = starts
        .iter()
        .zip(starts.iter().skip(1))
        .filter_map(|(address, next)| {
            if named.contains_key(address) {
                return None;
            }

            let length = usize::try_from(next - address)
                .ok()
                .filter(|length| *length < 64)?;
            let start = image.offset(*address)?;
            let name = std::str::from_utf8(phoenix.get(start..start + length)?).ok()?;
            is_control(name).then(|| name.to_owned())
        });
    let mut controls: BTreeSet<String> = unmeasured.collect();
    controls.extend(named.into_values());
    controls.extend(patterns(phoenix));

    controls.into_iter().collect()
}
