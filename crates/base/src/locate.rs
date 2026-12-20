use core::cell::OnceCell;
use core::ffi::{CStr, c_char, c_int};

const MH_MAGIC_64: u32 = 0xfeed_facf;
const LC_SEGMENT_64: u32 = 0x19;
const LC_FUNCTION_STARTS: u32 = 0x26;
const SECTION_TYPE: u32 = 0xff;
const S_ZEROFILL: u32 = 0x1;
const HEADER_SIZE: usize = 32;
const SEGMENT_SIZE: usize = 72;
const SECTION_SIZE: usize = 80;
const MAX_SEGMENTS: usize = 16;
const MAX_TARGETS: usize = 24;
const MAX_STRING_SECTIONS: usize = 8;
const MAX_DATA_SECTIONS: usize = 32;
const POINTER_SLOTS: usize = 16;

const PROPERTY_ANCHOR: [u8; 16] = [
    b't', b'e', b'x', b't', b'T', b'r', b'a', b'n', b's', b'f', b'o', b'r', b'm', 0, 0, 0xED,
];

#[repr(C)]
pub struct AstralImageView {
    pub image: *const u8,
    pub length: usize,
    pub slide: i64,
    pub file: c_int,
}

#[derive(Clone, Copy)]
struct Segment {
    vmaddr: u64,
    vmsize: u64,
    fileoff: u64,
}

#[derive(Clone, Copy)]
struct Section {
    addr: u64,
    size: u64,
}

struct Image<'a> {
    file: Option<&'a [u8]>,
    base: *const u8,
    segments: Vec<Segment>,
    text_base: u64,
    linkedit_vm: u64,
    linkedit_file: u64,
    slide: i64,
    text: Section,
    strings: Vec<Section>,
    data: Vec<Section>,
    starts: (u32, u32),
    decoded_starts: OnceCell<Vec<u64>>,
}

fn little32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn little64(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(offset..offset.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn name(data: &[u8], offset: usize) -> &[u8] {
    let field = data.get(offset..offset + 16).unwrap_or(&[]);

    &field[..field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len())]
}

impl<'a> Image<'a> {
    fn bytes(&self, vmaddr: u64, length: u64) -> Option<&'a [u8]> {
        let segment = self.segments.iter().find(|segment| {
            let end = vmaddr.checked_add(length);
            vmaddr >= segment.vmaddr
                && end.is_some_and(|end| end <= segment.vmaddr.saturating_add(segment.vmsize))
        })?;
        let length = usize::try_from(length).ok()?;

        match self.file {
            Some(file) => {
                let offset =
                    usize::try_from(segment.fileoff.checked_add(vmaddr - segment.vmaddr)?).ok()?;
                file.get(offset..offset.checked_add(length)?)
            }
            None => {
                let address = (vmaddr as i64).checked_add(self.slide)? as usize;
                Some(unsafe { core::slice::from_raw_parts(address as *const u8, length) })
            }
        }
    }

    fn function_starts(&self) -> Option<&'a [u8]> {
        let (offset, size) = self.starts;

        match self.file {
            Some(file) => file.get(offset as usize..(offset as usize).checked_add(size as usize)?),
            None => self.bytes(
                self.linkedit_vm
                    .checked_add(u64::from(offset).checked_sub(self.linkedit_file)?)?,
                u64::from(size),
            ),
        }
    }

    fn decode_starts(&self) -> Vec<u64> {
        let Some(starts) = self.function_starts() else {
            return Vec::new();
        };

        let (mut current, mut index, mut decoded) = (self.text_base, 0, Vec::new());

        while index < starts.len() {
            let (mut value, mut shift) = (0u64, 0);

            loop {
                let byte = starts[index];
                index += 1;

                if shift < 64 {
                    value |= u64::from(byte & 0x7f) << shift;
                }

                shift += 7;

                if byte & 0x80 == 0 || index >= starts.len() {
                    break;
                }
            }

            if value == 0 {
                break;
            }

            current = current.wrapping_add(value);
            decoded.push(current);
        }

        decoded
    }

    fn function_start(&self, address: u64) -> u64 {
        let starts = self.decoded_starts.get_or_init(|| self.decode_starts());
        let after = starts.partition_point(|start| *start <= address);

        if after == 0 { 0 } else { starts[after - 1] }
    }

    fn text_words(&self) -> Option<&'a [[u8; 4]]> {
        Some(
            self.bytes(self.text.addr, self.text.size)?
                .as_chunks::<4>()
                .0,
        )
    }
}

fn parse(view: &AstralImageView) -> Option<Image<'_>> {
    if view.image.is_null() {
        return None;
    }

    let file =
        (view.file != 0).then(|| unsafe { core::slice::from_raw_parts(view.image, view.length) });

    let header = match file {
        Some(file) => file,
        None => {
            let preamble = unsafe { core::slice::from_raw_parts(view.image, HEADER_SIZE) };
            let commands = little32(preamble, 20)? as usize;
            unsafe { core::slice::from_raw_parts(view.image, HEADER_SIZE + commands) }
        }
    };

    if little32(header, 0)? != MH_MAGIC_64 {
        return None;
    }

    let mut image = Image {
        file,
        base: view.image,
        segments: Vec::new(),
        text_base: 0,
        linkedit_vm: 0,
        linkedit_file: 0,
        slide: 0,
        text: Section { addr: 0, size: 0 },
        strings: Vec::new(),
        data: Vec::new(),
        starts: (0, 0),
        decoded_starts: OnceCell::new(),
    };

    let mut text = None;
    let mut starts = None;
    let mut cursor = HEADER_SIZE;

    for _ in 0..little32(header, 16)? {
        let command = little32(header, cursor)?;
        let size = little32(header, cursor + 4)? as usize;

        if command == LC_SEGMENT_64 {
            let segment = Segment {
                vmaddr: little64(header, cursor + 24)?,
                vmsize: little64(header, cursor + 32)?,
                fileoff: little64(header, cursor + 40)?,
            };

            if image.segments.len() < MAX_SEGMENTS {
                image.segments.push(segment);
            }

            match name(header, cursor + 8) {
                b"__TEXT" => image.text_base = segment.vmaddr,
                b"__LINKEDIT" => {
                    image.linkedit_vm = segment.vmaddr;
                    image.linkedit_file = segment.fileoff;
                }
                _ => {}
            }

            for index in 0..little32(header, cursor + 64)? as usize {
                let at = cursor + SEGMENT_SIZE + index * SECTION_SIZE;

                let section = Section {
                    addr: little64(header, at + 32)?,
                    size: little64(header, at + 40)?,
                };

                let flags = little32(header, at + 64)?;

                if name(header, at + 16).starts_with(b"__DATA")
                    && flags & SECTION_TYPE != S_ZEROFILL
                    && image.data.len() < MAX_DATA_SECTIONS
                {
                    image.data.push(section);
                }

                if name(header, at) == b"__const"
                    && !name(header, at + 16).starts_with(b"__DATA")
                    && flags & SECTION_TYPE != S_ZEROFILL
                    && image.strings.len() < MAX_STRING_SECTIONS
                {
                    image.strings.push(section);
                }

                if name(header, at + 16) != b"__TEXT" {
                    continue;
                }

                match name(header, at) {
                    b"__text" => text = Some(section),
                    b"__oslogstring" | b"__cstring"
                        if image.strings.len() < MAX_STRING_SECTIONS =>
                    {
                        image.strings.push(section)
                    }
                    _ => {}
                }
            }
        } else if command == LC_FUNCTION_STARTS {
            starts = Some((
                little32(header, cursor + 8)?,
                little32(header, cursor + 12)?,
            ));
        }

        cursor = cursor.checked_add(size)?;
    }

    image.text = text?;
    image.starts = starts?;
    image.slide = (image.base as i64).wrapping_sub(image.text_base as i64);

    Some(image)
}

fn needle_addresses(image: &Image, section: Section, needle: &[u8], out: &mut Vec<u64>) {
    let Some(bytes) = image.bytes(section.addr, section.size) else {
        return;
    };

    if needle.is_empty() || bytes.len() < needle.len() {
        return;
    }

    for offset in memchr::memmem::find_iter(bytes, needle) {
        out.push(section.addr + offset as u64);

        if out.len() >= MAX_TARGETS {
            return;
        }
    }
}

fn find_string(image: &Image, section: Section, needle: &[u8]) -> u64 {
    let Some(bytes) = image.bytes(section.addr, section.size) else {
        return 0;
    };

    let Some(offset) = memchr::memmem::find(bytes, needle) else {
        return 0;
    };

    let start = bytes[..offset]
        .iter()
        .rposition(|byte| *byte == 0)
        .map_or(0, |zero| zero + 1);

    section.addr + start as u64
}

fn matching_pcs(
    image: &Image,
    words: &[[u8; 4]],
    matches: impl Fn(&[[u8; 4]], usize, u32) -> bool + Sync,
) -> Vec<u64> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, 8);
    let chunk = words.len().div_ceil(threads).max(1);
    let text = image.text.addr;
    let mut found: Vec<u64> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..words.len())
            .step_by(chunk)
            .map(|first| {
                let matches = &matches;
                scope.spawn(move || {
                    (first..(first + chunk).min(words.len()))
                        .filter(|index| matches(words, *index, u32::from_le_bytes(words[*index])))
                        .map(|index| text + index as u64 * 4)
                        .collect::<Vec<u64>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    });
    found.sort_unstable();

    found
}

fn single_function(image: &Image, pcs: &[u64]) -> u64 {
    let mut found = 0;

    for pc in pcs {
        let function = image.function_start(*pc);

        if function == 0 || (found != 0 && found != function) {
            return 0;
        }

        found = function;
    }

    if found != 0 {
        found - image.text_base
    } else {
        0
    }
}

fn dominant_function(image: &Image, pcs: &[u64]) -> u64 {
    use std::collections::HashMap;
    let mut votes: HashMap<u64, usize> = HashMap::new();

    for pc in pcs {
        let function = image.function_start(*pc);

        if function != 0 {
            *votes.entry(function).or_default() += 1;
        }
    }

    votes
        .into_iter()
        .max_by_key(|(function, count)| (*count, *function))
        .map_or(0, |(function, _)| function - image.text_base)
}

fn decode_branch_target(pc: u64, word: u32) -> Option<u64> {
    if word & 0xfc00_0000 != 0x9400_0000 {
        return None;
    }

    let mut immediate = i64::from(word & 0x03ff_ffff);

    if immediate & (1 << 25) != 0 {
        immediate -= 1 << 26;
    }

    Some(pc.wrapping_add((immediate * 4) as u64))
}

fn calls_to(image: &Image, callee: u64) -> Vec<u64> {
    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    let target = image.text_base.wrapping_add(callee);
    let text = image.text.addr;

    matching_pcs(image, words, |_, index, word| {
        decode_branch_target(text + index as u64 * 4, word) == Some(target)
    })
}

fn references_to(image: &Image, targets: &[u64]) -> Vec<u64> {
    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    let text = image.text.addr;

    matching_pcs(image, words, |words, index, word| {
        decode_address_reference(words, index, word, text)
            .is_some_and(|target| targets.contains(&target))
    })
}

fn unique_caller(image: &Image, callee: u64) -> u64 {
    if callee == 0 {
        return 0;
    }

    let pcs = calls_to(image, callee);

    single_function(image, &pcs)
}

fn callers(image: &Image, callee: u64) -> Vec<u64> {
    if callee == 0 {
        return Vec::new();
    }

    let pcs = calls_to(image, callee);
    let mut functions = Vec::new();

    for pc in pcs {
        let function = image.function_start(pc);

        if function != 0 {
            let offset = function - image.text_base;

            if !functions.contains(&offset) {
                functions.push(offset);
            }
        }
    }

    functions
}

fn pointer_to(image: &Image, offset: u64) -> Vec<u64> {
    if offset == 0 {
        return Vec::new();
    }

    let target = (image.text_base.wrapping_add(offset) as i64).wrapping_add(image.slide) as u64;
    let needle = target.to_le_bytes();
    let mut found = Vec::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };

        for (index, window) in bytes.as_chunks::<8>().0.iter().enumerate() {
            if *window == needle {
                let slot = section.addr + (index as u64) * 8;
                found.push((slot as i64).wrapping_add(image.slide) as u64);

                if found.len() >= POINTER_SLOTS {
                    return found;
                }
            }
        }
    }

    found
}

fn decode_address_reference(words: &[[u8; 4]], index: usize, word: u32, text: u64) -> Option<u64> {
    if word & 0x9f00_0000 != 0x9000_0000 {
        return None;
    }

    let register = word & 31;
    let mut immediate = i64::from((((word >> 5) & 0x7ffff) << 2) | ((word >> 29) & 3));

    if immediate & (1 << 20) != 0 {
        immediate -= 1 << 21;
    }

    let pc = text + index as u64 * 4;
    let page = (pc & !0xfff).wrapping_add((immediate << 12) as u64);

    words[index + 1..]
        .iter()
        .take(4)
        .map(|add| u32::from_le_bytes(*add))
        .find(|add| add & 0xffc0_0000 == 0x9100_0000 && (add >> 5) & 31 == register)
        .map(|add| page + u64::from((add >> 10) & 0xfff))
}

fn function_referencing(image: &Image, needle: &[u8]) -> u64 {
    if needle.is_empty() {
        return 0;
    }

    let mut targets = Vec::new();

    for section in &image.strings {
        if targets.len() + 2 > MAX_TARGETS {
            break;
        }

        let address = find_string(image, *section, needle);

        if address != 0 {
            targets.extend([address, address.wrapping_sub(0x20)]);
        }
    }

    if targets.is_empty() {
        return 0;
    }

    let pcs = references_to(image, &targets);

    single_function(image, &pcs)
}

fn const_referencing(image: &Image, needle: &[u8]) -> u64 {
    if needle.is_empty() {
        return 0;
    }

    let mut targets = Vec::new();

    for section in &image.strings {
        if targets.len() >= MAX_TARGETS {
            break;
        }

        needle_addresses(image, *section, needle, &mut targets);
    }

    if targets.is_empty() {
        return 0;
    }

    let pcs = references_to(image, &targets);

    dominant_function(image, &pcs)
}

fn printable(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.iter().all(|byte| *byte > 32 && *byte < 127)
}

fn decode_string<'a>(image: &Image<'a>, entry: &'a [u8]) -> Option<&'a [u8]> {
    let discriminator = entry[15];

    if discriminator >> 4 == 0xE {
        let length = usize::from(discriminator & 0xF);

        if entry[length..15].iter().any(|byte| *byte != 0) {
            return None;
        }

        return printable(&entry[..length]).then(|| &entry[..length]);
    }

    let flags = little64(entry, 0)?;
    let object = little64(entry, 8)?;

    if !matches!(flags >> 60, 0x8 | 0x9 | 0xC | 0xD) {
        return None;
    }

    let length = flags & 0xFFFF_FFFF_FFFF;

    if length == 0 || length > 255 {
        return None;
    }

    let address = if image.file.is_some() {
        if (object >> 36) & 0xFF != 0x80 {
            return None;
        }

        image
            .text_base
            .wrapping_add(object & 0xF_FFFF_FFFF)
            .wrapping_add(32)
    } else {
        if object >> 60 != 0x8 {
            return None;
        }

        (object & 0x0FFF_FFFF_FFFF_FFFF)
            .wrapping_add(32)
            .wrapping_sub(image.slide as u64)
    };

    image
        .bytes(address, length)
        .filter(|bytes| printable(bytes))
}

fn property_names<'a>(image: &Image<'a>, capacity: usize) -> Vec<&'a [u8]> {
    for section in &image.data {
        let Some(bytes) = image
            .bytes(section.addr, section.size)
            .filter(|bytes| bytes.len() >= 16)
        else {
            continue;
        };

        let mut offset = 0;

        while offset + 16 <= bytes.len() {
            if bytes[offset..offset + 16] != PROPERTY_ANCHOR {
                offset += 8;
                continue;
            }

            let mut start = offset;

            while start >= 16 && decode_string(image, &bytes[start - 16..start]).is_some() {
                start -= 16;
            }

            return bytes[start..]
                .as_chunks::<16>()
                .0
                .iter()
                .take(capacity)
                .map_while(|entry| decode_string(image, entry))
                .collect();
        }
    }

    Vec::new()
}

fn view<'a>(view: *const AstralImageView) -> Option<Image<'a>> {
    parse(unsafe { view.as_ref() }?)
}

fn phoenix_access_gate(image: &Image) -> Option<Vec<u64>> {
    use super::phoenix_gate;
    let mut strings = Vec::new();

    for section in &image.strings {
        let bytes = image.bytes(section.addr, section.size)?;
        strings.extend(
            phoenix_gate::experiment_offsets(bytes).map(|offset| section.addr + offset as u64),
        );
    }

    let mut descriptors = Vec::new();

    for section in &image.data {
        let bytes = image.bytes(section.addr, section.size)?;

        for (index, pointer) in bytes.as_chunks::<8>().0.iter().enumerate() {
            let pointer = u64::from_le_bytes(*pointer);

            let target = if image.file.is_some() {
                image.text_base + (pointer & 0xffff_ffff)
            } else {
                pointer.wrapping_sub(image.slide as u64)
            };

            if strings.contains(&target) {
                descriptors.push(section.addr + index as u64 * 8);
            }
        }
    }

    let mut starts = Vec::new();
    let mut address = image.text_base;
    let (mut value, mut shift) = (0u64, 0);

    for byte in image.function_starts()? {
        if shift >= 64 {
            return None;
        }

        value |= u64::from(byte & 0x7f) << shift;

        if byte & 0x80 != 0 {
            shift += 7;
            continue;
        }

        if value == 0 {
            break;
        }

        address = address.checked_add(value)?;

        if address >= image.text.addr && address < image.text.addr + image.text.size {
            starts.push(address);
        }

        value = 0;
        shift = 0;
    }

    let text = image.bytes(image.text.addr, image.text.size)?;

    phoenix_gate::evaluators(text, image.text.addr, &starts, &descriptors)
        .or_else(|_| {
            phoenix_gate::referencing_evaluators(text, image.text.addr, &strings, &descriptors)
        })
        .or_else(|_| {
            let names: Vec<&[u8]> = strings
                .iter()
                .filter_map(|name| image.bytes(*name, phoenix_gate::EXPERIMENT_NAME_LENGTH))
                .collect();
            phoenix_gate::hashed_evaluators(text, image.text.addr, &starts, &names)
        })
        .ok()
        .map(|entries| {
            entries
                .into_iter()
                .map(|entry| entry - image.text_base)
                .collect()
        })
}

fn build_expiry_check(image: &Image) -> Option<u64> {
    use super::build_expiry::{BUILD_EXPIRED_LOG, Code, locate};
    let mut literals = Vec::new();

    for section in &image.strings {
        needle_addresses(image, *section, BUILD_EXPIRED_LOG, &mut literals);
    }

    let starts = image.decoded_starts.get_or_init(|| image.decode_starts());
    let code = Code {
        bytes: image.bytes(image.text.addr, image.text.size)?,
        address: image.text.addr,
        starts,
    };

    locate(&code, &literals).map(|state| state - image.text_base)
}

pub fn build_expiry(view: &AstralImageView) -> u64 {
    parse(view)
        .and_then(|image| build_expiry_check(&image))
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_phoenix_access_gate(
    image: *const AstralImageView,
    out: *mut u64,
    capacity: usize,
) -> usize {
    if out.is_null() || capacity < super::phoenix_gate::MAX_EVALUATORS {
        return 0;
    }

    let Some(entries) = view(image).and_then(|image| phoenix_access_gate(&image)) else {
        return 0;
    };

    unsafe { core::slice::from_raw_parts_mut(out, entries.len()) }.copy_from_slice(&entries);

    entries.len()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_function_referencing(
    image: *const AstralImageView,
    needle: *const c_char,
) -> u64 {
    if needle.is_null() {
        return 0;
    }

    view(image).map_or(0, |image| {
        function_referencing(&image, unsafe { CStr::from_ptr(needle) }.to_bytes())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_unique_caller(
    image: *const AstralImageView,
    callee: u64,
) -> u64 {
    view(image).map_or(0, |image| unique_caller(&image, callee))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_const_referencing(
    image: *const AstralImageView,
    needle: *const c_char,
) -> u64 {
    if needle.is_null() {
        return 0;
    }

    view(image).map_or(0, |image| {
        const_referencing(&image, unsafe { CStr::from_ptr(needle) }.to_bytes())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_callers(
    image: *const AstralImageView,
    callee: u64,
    out: *mut u64,
    capacity: usize,
) -> usize {
    if out.is_null() {
        return 0;
    }

    let Some(image) = view(image) else { return 0 };
    let found = callers(&image, callee);
    let out = unsafe { core::slice::from_raw_parts_mut(out, capacity) };
    let count = found.len().min(capacity);
    out[..count].copy_from_slice(&found[..count]);

    count
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_pointer_to(
    image: *const AstralImageView,
    offset: u64,
    out: *mut u64,
    capacity: usize,
) -> usize {
    if out.is_null() {
        return 0;
    }

    let Some(image) = view(image) else { return 0 };
    let found = pointer_to(&image, offset);
    let out = unsafe { core::slice::from_raw_parts_mut(out, capacity) };
    let count = found.len().min(capacity);
    out[..count].copy_from_slice(&found[..count]);

    count
}

fn host_call_of(image: &Image, ops_arrived: u64) -> u64 {
    unique_caller(
        image,
        unique_caller(image, unique_caller(image, ops_arrived)),
    )
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_host_call(
    image: *const AstralImageView,
    ops_arrived: u64,
) -> u64 {
    view(image).map_or(0, |image| host_call_of(&image, ops_arrived))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_read_property_names(
    image: *const AstralImageView,
    names: *mut *const c_char,
    capacity: usize,
    storage: *mut c_char,
    storage_size: usize,
) -> usize {
    let Some(image) = view(image) else { return 0 };

    if names.is_null() || storage.is_null() {
        return 0;
    }

    let names = unsafe { core::slice::from_raw_parts_mut(names, capacity) };
    let storage = unsafe { core::slice::from_raw_parts_mut(storage.cast::<u8>(), storage_size) };
    let mut used = 0;
    let mut count = 0;

    for text in property_names(&image, capacity) {
        if used + text.len() + 1 > storage.len() {
            break;
        }

        storage[used..used + text.len()].copy_from_slice(text);
        storage[used + text.len()] = 0;
        names[count] = storage[used..].as_ptr().cast();
        used += text.len() + 1;
        count += 1;
    }

    count
}

fn host_name_entry<'a>(
    image: &Image<'a>,
    words: &'a [[u8; 8]],
    at: usize,
) -> Option<(&'a [u8], u16)> {
    let window = words.get(at..at.checked_add(3)?)?;
    let number = u16::try_from(i64::from_le_bytes(window[2])).ok()?;

    decode_string(image, window[..2].as_flattened()).map(|text| (text, number))
}

fn host_names_of<'a>(image: &Image<'a>) -> Vec<(&'a [u8], u16)> {
    let mut entries = Vec::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };

        let words = bytes.as_chunks::<8>().0;

        for at in 0..words.len() {
            let Some(entry) = host_name_entry(image, words, at) else {
                continue;
            };

            let neighbour = host_name_entry(image, words, at + 3).is_some()
                || at
                    .checked_sub(3)
                    .and_then(|before| host_name_entry(image, words, before))
                    .is_some();

            if neighbour {
                entries.push(entry);
            }
        }
    }

    entries
}

pub fn host_names(view: &AstralImageView) -> Vec<(String, u16)> {
    let Some(image) = parse(view) else {
        return Vec::new();
    };

    host_names_of(&image)
        .into_iter()
        .map(|(text, number)| (String::from_utf8_lossy(text).into_owned(), number))
        .collect()
}

pub struct InstructionPattern {
    pub name: &'static str,
    pub words: &'static [(u32, u32)],
}

pub const HOST_CALLBACKS_BOX: InstructionPattern = InstructionPattern {
    name: "host callbacks box",
    words: &[
        (0x9f00_001f, 0x9000_0001),
        (0xffc0_03ff, 0x9100_0021),
        (0xffff_ffff, 0x9100_23e8),
        (0xfc00_0000, 0x9400_0000),
        (0xffff_ffff, 0x5280_0500),
        (0xfc00_0000, 0x9400_0000),
        (0xff00_001f, 0xb400_0000),
    ],
};

pub const OPS_ARRIVED_PROLOGUE: InstructionPattern = InstructionPattern {
    name: "opsArrived prologue",
    words: &[
        (0xffff_ffff, 0xa9ba_6ffc),
        (0xffff_ffff, 0xa901_67fa),
        (0xffff_ffff, 0xa902_5ff8),
        (0xffff_ffff, 0xa903_57f6),
        (0xffff_ffff, 0xa904_4ff4),
        (0xffff_ffff, 0xa905_7bfd),
        (0xffff_ffff, 0x9101_43fd),
        (0xffc0_03ff, 0xd100_03ff),
        (0xffff_ffff, 0x9100_03f3),
        (0xffff_ffe0, 0xaa01_03e0),
        (0xffff_ffe0, 0xaa00_03e0),
        (0xffff_ffff, 0xd280_0000),
        (0xfc00_0000, 0x9400_0000),
        (0xffff_ffff, 0xf85f_8008),
        (0xffff_ffff, 0xa901_8268),
    ],
};

pub const HOST_CALL_WRAPPER: InstructionPattern = InstructionPattern {
    name: "host call wrapper",
    words: &[
        (0xffff_ffff, 0xa9bf_7bfd),
        (0xffff_ffff, 0x9100_03fd),
        (0xfc00_0000, 0x9400_0000),
        (0xffff_ffff, 0x1200_0000),
        (0xffff_ffff, 0xa8c1_7bfd),
        (0xffff_ffff, 0xd65f_03c0),
        (0xffff_ffff, 0xa9bc_5ff8),
        (0xffff_ffff, 0xa901_57f6),
        (0xffff_ffff, 0xa902_4ff4),
        (0xffff_ffff, 0xa903_7bfd),
        (0xffff_ffff, 0x9100_c3fd),
        (0xff00_001f, 0xb400_0000),
    ],
};

pub const PATTERNS: &[InstructionPattern] =
    &[HOST_CALLBACKS_BOX, OPS_ARRIVED_PROLOGUE, HOST_CALL_WRAPPER];

fn matches_pattern(words: &[[u8; 4]], index: usize, pattern: &InstructionPattern) -> bool {
    pattern
        .words
        .iter()
        .enumerate()
        .all(|(offset, (mask, value))| {
            words
                .get(index + offset)
                .is_some_and(|word| u32::from_le_bytes(*word) & mask == *value)
        })
}

fn pattern_sites(image: &Image, pattern: &InstructionPattern) -> Vec<u64> {
    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    matching_pcs(image, words, |words, index, _| {
        matches_pattern(words, index, pattern)
    })
}

pub fn pattern_sites_in(view: &AstralImageView, pattern: &InstructionPattern) -> Vec<u64> {
    parse(view).map_or_else(Vec::new, |image| {
        pattern_sites(&image, pattern)
            .into_iter()
            .map(|site| site - image.text_base)
            .collect()
    })
}

pub fn unique_pattern_site(view: &AstralImageView, pattern: &InstructionPattern) -> u64 {
    match pattern_sites_in(view, pattern)[..] {
        [site] => site,
        _ => 0,
    }
}

pub const OPS_ARRIVED_NEEDLE: &CStr = c"ops batch dropped";

pub const VIA_STRING_XREF: &str = "string xref";
pub const VIA_CALLER_CHAIN: &str = "caller chain";
pub const VIA_BYTE_PATTERN: &str = "byte pattern";
pub const VIA_DATA_SHAPE: &str = "data shape";
pub const VIA_VEC_STRIDE: &str = "vec stride";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Located {
    pub offset: u64,
    pub via: Option<&'static str>,
}

type LocatorStep<'a> = (&'static str, &'a dyn Fn() -> u64);

pub fn first_hit(chain: &[LocatorStep]) -> Located {
    chain
        .iter()
        .find_map(|(via, locate)| match locate() {
            0 => None,
            offset => Some(Located {
                offset,
                via: Some(via),
            }),
        })
        .unwrap_or_default()
}

pub fn located_hook_points(view: &AstralImageView) -> (Located, Located) {
    let Some(image) = parse(view) else {
        return (Located::default(), Located::default());
    };

    let ops_arrived = first_hit(&[
        (VIA_STRING_XREF, &|| {
            function_referencing(&image, OPS_ARRIVED_NEEDLE.to_bytes())
        }),
        (VIA_BYTE_PATTERN, &|| {
            unique_pattern_site(view, &OPS_ARRIVED_PROLOGUE)
        }),
    ]);

    let host_call = first_hit(&[
        (VIA_CALLER_CHAIN, &|| {
            host_call_of(&image, ops_arrived.offset)
        }),
        (VIA_BYTE_PATTERN, &|| {
            unique_pattern_site(view, &HOST_CALL_WRAPPER)
        }),
    ]);

    (ops_arrived, host_call)
}

pub fn hook_points(view: &AstralImageView) -> (u64, u64) {
    let (ops_arrived, host_call) = located_hook_points(view);

    (ops_arrived.offset, host_call.offset)
}

pub fn function_words(view: &AstralImageView, offset: u64, count: usize) -> Vec<u32> {
    let Some(image) = parse(view) else {
        return Vec::new();
    };

    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    let address = image.text_base.wrapping_add(offset);

    let Some(first) = address
        .checked_sub(image.text.addr)
        .and_then(|delta| usize::try_from(delta / 4).ok())
    else {
        return Vec::new();
    };

    words
        .iter()
        .skip(first)
        .take(count)
        .map(|word| u32::from_le_bytes(*word))
        .collect()
}

const VTABLE_TRAMPOLINE: [u32; 3] = [0xf940_0804, 0xf940_0000, 0xd61f_0080];
const VTABLE_RELEASE_STUB: [u32; 5] = [
    0xf940_0c01,
    0xb400_0061,
    0xf940_0000,
    0xd61f_0020,
    0xd65f_03c0,
];
const MAX_CALLBACKS_SIZE: u64 = 0x100;
const POINTER_ALIGN: u64 = 8;

fn host_vtable_by_pattern(image: &Image) -> Option<u64> {
    let words = image.text_words()?;

    let [site] = pattern_sites(image, &HOST_CALLBACKS_BOX)[..] else {
        return None;
    };

    let index = usize::try_from((site - image.text.addr) / 4).ok()?;

    decode_address_reference(
        words,
        index,
        u32::from_le_bytes(words[index]),
        image.text.addr,
    )
    .map(|vtable| vtable - image.text_base)
}

fn code_offset(image: &Image, pointer: u64) -> u64 {
    if image.file.is_some() {
        pointer & 0xF_FFFF_FFFF
    } else {
        pointer
            .wrapping_sub(image.slide as u64)
            .wrapping_sub(image.text_base)
    }
}

fn is_trampoline(image: &Image, offset: u64) -> bool {
    image
        .bytes(image.text_base.wrapping_add(offset), 12)
        .is_some_and(|bytes| {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .zip(VTABLE_TRAMPOLINE)
                .all(|(word, expected)| u32::from_le_bytes(*word) == expected)
        })
}

fn is_release_stub(image: &Image, offset: u64) -> bool {
    image
        .bytes(image.text_base.wrapping_add(offset), 20)
        .is_some_and(|bytes| {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .zip(VTABLE_RELEASE_STUB)
                .all(|(word, expected)| u32::from_le_bytes(*word) == expected)
        })
}

fn forwards_through_stub(image: &Image, call: u64, forward: u64, stub: Option<&[u8; 8]>) -> bool {
    stub.map(|stub| code_offset(image, u64::from_le_bytes(*stub)))
        .is_some_and(|stub| stub < forward && forward < call && is_release_stub(image, stub))
}

fn is_host_vtable(image: &Image, words: &[[u8; 8]]) -> bool {
    let [_, size, align, call, forward, ..] = words else {
        return false;
    };

    let size = u64::from_le_bytes(*size);

    if u64::from_le_bytes(*align) != POINTER_ALIGN
        || size == 0
        || size > MAX_CALLBACKS_SIZE
        || size % POINTER_ALIGN != 0
    {
        return false;
    }

    let forward = code_offset(image, u64::from_le_bytes(*forward));
    let call = code_offset(image, u64::from_le_bytes(*call));

    (call == forward + 12 && is_trampoline(image, forward))
        || forwards_through_stub(image, call, forward, words.get(5))
}

fn host_vtable_by_shape(image: &Image) -> Option<u64> {
    let mut found = Vec::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };

        let words = bytes.as_chunks::<8>().0;

        for index in 0..words.len() {
            if is_host_vtable(image, &words[index..words.len().min(index + 6)]) {
                found.push(section.addr + index as u64 * 8 - image.text_base);
            }
        }
    }

    match found[..] {
        [vtable] => Some(vtable),
        _ => None,
    }
}

fn located_host_vtable_of(image: &Image) -> Located {
    first_hit(&[
        (VIA_BYTE_PATTERN, &|| {
            host_vtable_by_pattern(image).unwrap_or(0)
        }),
        (VIA_DATA_SHAPE, &|| host_vtable_by_shape(image).unwrap_or(0)),
    ])
}

fn host_vtable_of(image: &Image) -> Option<u64> {
    Some(located_host_vtable_of(image).offset).filter(|offset| *offset != 0)
}

pub fn located_host_vtable(view: &AstralImageView) -> Located {
    parse(view).map_or_else(Located::default, |image| located_host_vtable_of(&image))
}

pub fn host_vtable(view: &AstralImageView) -> Option<u64> {
    host_vtable_of(&parse(view)?)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_host_vtable(image: *const AstralImageView) -> u64 {
    view(image)
        .and_then(|image| host_vtable_of(&image))
        .unwrap_or(0)
}

const REDUCER_DOMAIN_ENTRY: usize = 32;
const REDUCER_ENTRY: u64 = 24;
const MAX_DOMAIN_REDUCERS: u64 = 128;
const MIN_REDUCER_DOMAINS: usize = 8;

pub type ReducerDomains = Vec<(String, Vec<String>)>;
type RawDomain<'a> = (&'a [u8], Vec<&'a [u8]>);

fn is_dispatch_type(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn is_domain_name(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

fn pointer_target(image: &Image, pointer: u64) -> u64 {
    if image.file.is_some() {
        image.text_base.wrapping_add(pointer & LOW_POINTER_BITS)
    } else {
        pointer.wrapping_sub(image.slide as u64)
    }
}

fn reducer_domain<'a>(image: &Image<'a>, entry: &[u8]) -> Option<RawDomain<'a>> {
    let name = field_name(image, entry).filter(|name| is_domain_name(name))?;
    let list = pointer_target(image, little64(entry, 16)?);
    let count = little64(entry, 24).filter(|count| (1..=MAX_DOMAIN_REDUCERS).contains(count))?;
    let reducers = image.bytes(list, count * REDUCER_ENTRY)?;
    let dispatches = reducers
        .chunks(REDUCER_ENTRY as usize)
        .map(|reducer| field_name(image, reducer).filter(|name| is_dispatch_type(name)))
        .collect::<Option<Vec<_>>>()?;

    Some((name, dispatches))
}

fn reducer_run<'a>(image: &Image<'a>, bytes: &[u8], start: usize) -> Vec<RawDomain<'a>> {
    (start..)
        .step_by(REDUCER_DOMAIN_ENTRY)
        .map_while(|offset| {
            reducer_domain(image, bytes.get(offset..offset + REDUCER_DOMAIN_ENTRY)?)
        })
        .collect()
}

fn reducer_table_of<'a>(image: &Image<'a>) -> Option<(u64, Vec<RawDomain<'a>>)> {
    let mut found = Vec::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };
        let mut offset = 0;

        while offset + REDUCER_DOMAIN_ENTRY <= bytes.len() {
            let run = reducer_run(image, bytes, offset);

            if run.len() >= MIN_REDUCER_DOMAINS {
                let next = offset + run.len() * REDUCER_DOMAIN_ENTRY;
                found.push((section.addr + offset as u64 - image.text_base, run));
                offset = next;
            } else {
                offset += 8;
            }
        }
    }

    match <[_; 1]>::try_from(found) {
        Ok([table]) => Some(table),
        Err(_) => None,
    }
}

fn owned_domains(domains: Vec<RawDomain>) -> ReducerDomains {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();

    domains
        .into_iter()
        .map(|(name, dispatches)| (text(name), dispatches.into_iter().map(text).collect()))
        .collect()
}

pub fn located_reducer_table(view: &AstralImageView) -> (Located, ReducerDomains) {
    let Some((offset, domains)) = parse(view).and_then(|image| {
        reducer_table_of(&image).map(|(offset, domains)| (offset, owned_domains(domains)))
    }) else {
        return (Located::default(), Vec::new());
    };

    (
        Located {
            offset,
            via: Some(VIA_DATA_SHAPE),
        },
        domains,
    )
}

const MAX_FIELD_NAME: u64 = 64;
const LOW_POINTER_BITS: u64 = 0xffff_ffff;

fn is_field_name(bytes: &[u8]) -> bool {
    bytes
        .first()
        .is_some_and(|first| first.is_ascii_alphabetic() || *first == b'_')
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

fn field_name<'a>(image: &Image<'a>, entry: &[u8]) -> Option<&'a [u8]> {
    let pointer = little64(entry, 0)?;
    let length = little64(entry, 8)?;

    if length == 0 || length > MAX_FIELD_NAME {
        return None;
    }

    let address = if image.file.is_some() {
        image.text_base.wrapping_add(pointer & LOW_POINTER_BITS)
    } else {
        pointer.wrapping_sub(image.slide as u64)
    };

    image
        .bytes(address, length)
        .filter(|bytes| is_field_name(bytes))
}

fn field_entries<'a>(image: &Image<'a>) -> std::collections::HashMap<u64, &'a [u8]> {
    let mut entries = std::collections::HashMap::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };

        for (index, _) in bytes.as_chunks::<8>().0.iter().enumerate() {
            let offset = index * 8;

            if let Some(name) = bytes
                .get(offset..offset + 16)
                .and_then(|entry| field_name(image, entry))
            {
                entries.insert(section.addr + offset as u64, name);
            }
        }
    }

    entries
}

fn serde_tables_of<'a>(image: &Image<'a>) -> Vec<(u64, Vec<&'a [u8]>)> {
    let entries = field_entries(image);

    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    let text = image.text.addr;
    let mut starts: Vec<u64> = words
        .iter()
        .enumerate()
        .filter_map(|(index, word)| {
            decode_address_reference(words, index, u32::from_le_bytes(*word), text)
        })
        .filter(|target| entries.contains_key(target))
        .collect();
    starts.sort_unstable();
    starts.dedup();

    starts
        .iter()
        .map(|start| {
            let names = (0..)
                .map(|index| start + index * 16)
                .take_while(|address| *address == *start || starts.binary_search(address).is_err())
                .map_while(|address| entries.get(&address).copied())
                .collect();
            (*start, names)
        })
        .collect()
}

pub fn serde_tables(view: &AstralImageView) -> Vec<(u64, Vec<String>)> {
    parse(view).map_or_else(Vec::new, |image| {
        serde_tables_of(&image)
            .into_iter()
            .map(|(address, names)| {
                let names = names
                    .into_iter()
                    .map(|name| String::from_utf8_lossy(name).into_owned())
                    .collect();
                (address, names)
            })
            .collect()
    })
}

pub fn serde_struct(view: &AstralImageView, fields: &[&str]) -> Option<u64> {
    let image = parse(view)?;
    let mut matches = serde_tables_of(&image)
        .into_iter()
        .filter(|(_, names)| {
            names.len() == fields.len()
                && names
                    .iter()
                    .zip(fields)
                    .all(|(name, field)| *name == field.as_bytes())
        })
        .map(|(address, _)| address);
    let found = matches.next()?;

    matches.next().is_none().then_some(found)
}

const LOCATION_SIZE: usize = 24;
const MAX_LOCATION_FILE: u64 = 512;
const MAX_LOCATIONS: usize = 64;

fn string_at<'a>(image: &Image<'a>, runtime: u64, length: u64) -> Option<&'a [u8]> {
    let address = (runtime as i64).wrapping_sub(image.slide) as u64;

    image
        .strings
        .iter()
        .any(|section| address >= section.addr && address + length <= section.addr + section.size)
        .then(|| image.bytes(address, length))
        .flatten()
}

fn panic_locations(image: &Image, file: &[u8], line: u32) -> Vec<u64> {
    let mut found = Vec::new();

    for section in &image.data {
        let Some(bytes) = image.bytes(section.addr, section.size) else {
            continue;
        };
        let mut offset = 0;

        while offset + LOCATION_SIZE <= bytes.len() {
            let (Some(pointer), Some(length), Some(stored_line)) = (
                little64(bytes, offset),
                little64(bytes, offset + 8),
                little32(bytes, offset + 16),
            ) else {
                break;
            };

            let plausible = length >= file.len() as u64
                && length <= MAX_LOCATION_FILE
                && stored_line != 0
                && (line == 0 || stored_line == line);

            if plausible
                && string_at(image, pointer, length).is_some_and(|path| path.ends_with(file))
            {
                found.push(section.addr + offset as u64);

                if found.len() >= MAX_LOCATIONS {
                    return found;
                }
            }

            offset += 8;
        }
    }

    found
}

pub fn panic_location_functions(view: &AstralImageView, file: &str, line: u32) -> Vec<u64> {
    let Some(image) = parse(view) else {
        return Vec::new();
    };

    if file.is_empty() {
        return Vec::new();
    }

    let locations = panic_locations(&image, file.as_bytes(), line);

    if locations.is_empty() {
        return Vec::new();
    }

    let Some(words) = image.text_words() else {
        return Vec::new();
    };

    let text = image.text.addr;
    let pcs = matching_pcs(&image, words, |words, index, word| {
        decode_address_reference(words, index, word, text)
            .is_some_and(|target| locations.contains(&target))
    });
    let mut functions: Vec<u64> = pcs
        .iter()
        .map(|pc| image.function_start(*pc))
        .filter(|start| *start != 0)
        .map(|start| start - image.text_base)
        .collect();
    functions.sort_unstable();
    functions.dedup();

    functions
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn astral_locate_panic_location(
    image: *const AstralImageView,
    file: *const c_char,
    line: u32,
) -> u64 {
    if file.is_null() {
        return 0;
    }

    let Some(view) = (unsafe { image.as_ref() }) else {
        return 0;
    };
    let file = unsafe { CStr::from_ptr(file) }.to_string_lossy();

    match panic_location_functions(view, &file, line).as_slice() {
        [only] => *only,
        _ => 0,
    }
}

const DEBUG_SCAN_LIMIT: usize = 4096;
const DEBUG_CALL_WINDOW: usize = 24;
const STACK_POINTER: u32 = 31;
const REGISTER_ARGUMENTS: [usize; 5] = [3, 4, 5, 6, 7];

struct Instruction {
    mask: u32,
    bits: u32,
}

impl Instruction {
    const ADDRESS_OF_PAGE: Self = Self::new(0x9f00_0000, 0x9000_0000);
    const ADD_IMMEDIATE: Self = Self::new(0xff00_0000, 0x9100_0000);
    const SUBTRACT_IMMEDIATE: Self = Self::new(0xff00_0000, 0xd100_0000);
    const MOVE_REGISTER: Self = Self::new(0xffe0_ffe0, 0xaa00_03e0);
    const MOVE_NUMBER: Self = Self::new(0x7f80_0000, 0x5280_0000);
    const PAIR_AT_OFFSET: Self = Self::new(0xff80_0000, 0xa900_0000);
    const PAIR_INDEXED: Self = Self::new(0xfe80_0000, 0xa880_0000);
    const STORE: Self = Self::new(0xffc0_0000, 0xf900_0000);
    const STORE_UNSCALED: Self = Self::new(0xffe0_0c00, 0xf800_0000);
    const LOAD: Self = Self::new(0xffc0_0000, 0xf940_0000);
    const CALL: Self = Self::new(0xfc00_0000, 0x9400_0000);
    const STORE_WORD: Self = Self::new(0xffc0_0000, 0xb900_0000);
    const STORE_BYTE: Self = Self::new(0xffc0_0000, 0x3900_0000);
    const STORE_HALF: Self = Self::new(0xffc0_0000, 0x7900_0000);
    const BRANCH_IF: Self = Self::new(0xff00_0000, 0x5400_0000);
    const COMPARE_AND_BRANCH: Self = Self::new(0x7e00_0000, 0x3400_0000);
    const BRANCH: Self = Self::new(0xfc00_0000, 0x1400_0000);
    const RETURN: Self = Self::new(0xffff_fc1f, 0xd65f_0000);

    const fn new(mask: u32, bits: u32) -> Self {
        Instruction { mask, bits }
    }

    const fn matches(&self, word: u32) -> bool {
        word & self.mask == self.bits
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Held {
    Unknown,
    Field(u64),
    Stack(i64),
    Address(u64),
    Number(u64),
}

struct Tracker {
    registers: [Held; 32],
    stack_pointer: i64,
    memory: std::collections::HashMap<i64, Held>,
}

impl Tracker {
    fn new() -> Self {
        let mut registers = [Held::Unknown; 32];
        registers[0] = Held::Field(0);

        Tracker {
            registers,
            stack_pointer: 0,
            memory: std::collections::HashMap::new(),
        }
    }

    fn base(&self, register: u32) -> Held {
        if register == STACK_POINTER {
            Held::Stack(self.stack_pointer)
        } else {
            self.registers[register as usize]
        }
    }

    fn set(&mut self, register: u32, value: Held) {
        if register == STACK_POINTER {
            if let Held::Stack(offset) = value {
                self.stack_pointer = offset;
            }
        } else {
            self.registers[register as usize] = value;
        }
    }

    fn store(&mut self, base: u32, offset: i64, values: &[u32]) {
        let Held::Stack(address) = self.base(base) else {
            return;
        };

        for (index, register) in values.iter().enumerate() {
            let value = if *register == STACK_POINTER {
                Held::Unknown
            } else {
                self.registers[*register as usize]
            };
            self.memory
                .insert(address + offset + index as i64 * 8, value);
        }
    }

    fn load(&self, base: u32, offset: i64) -> Held {
        match self.base(base) {
            Held::Stack(address) => self
                .memory
                .get(&(address + offset))
                .copied()
                .unwrap_or(Held::Unknown),
            Held::Field(0) if offset == 0 => Held::Field(0),
            _ => Held::Unknown,
        }
    }

    fn step(&mut self, pc: u64, word: u32) {
        let destination = word & 31;
        let source = (word >> 5) & 31;

        if Instruction::ADDRESS_OF_PAGE.matches(word) {
            let mut immediate = i64::from((((word >> 5) & 0x7ffff) << 2) | ((word >> 29) & 3));

            if immediate & (1 << 20) != 0 {
                immediate -= 1 << 21;
            }

            let page = (pc & !0xfff).wrapping_add((immediate << 12) as u64);
            self.set(destination, Held::Address(page));
        } else if Instruction::ADD_IMMEDIATE.matches(word)
            || Instruction::SUBTRACT_IMMEDIATE.matches(word)
        {
            let shift = if word & (1 << 22) != 0 { 12 } else { 0 };
            let amount = i64::from((word >> 10) & 0xfff) << shift;
            let amount = if word & 0x4000_0000 != 0 {
                -amount
            } else {
                amount
            };
            let value = match self.base(source) {
                Held::Field(offset) => Held::Field(offset.wrapping_add(amount as u64)),
                Held::Stack(offset) => Held::Stack(offset + amount),
                Held::Address(address) => Held::Address(address.wrapping_add(amount as u64)),
                _ => Held::Unknown,
            };
            self.set(destination, value);
        } else if Instruction::MOVE_REGISTER.matches(word) {
            self.set(destination, self.registers[((word >> 16) & 31) as usize]);
        } else if Instruction::MOVE_NUMBER.matches(word) {
            let shift = ((word >> 21) & 3) * 16;
            self.set(
                destination,
                Held::Number(u64::from((word >> 5) & 0xffff) << shift),
            );
        } else if Instruction::PAIR_AT_OFFSET.matches(word)
            || Instruction::PAIR_INDEXED.matches(word)
        {
            let mut immediate = i64::from((word >> 15) & 0x7f);

            if immediate & 0x40 != 0 {
                immediate -= 0x80;
            }

            let offset = immediate * 8;
            let indexed = !Instruction::PAIR_AT_OFFSET.matches(word);
            let before = word & 0x0100_0000 != 0;
            let second = (word >> 10) & 31;

            if word & (1 << 22) != 0 {
                self.set(destination, Held::Unknown);
                self.set(second, Held::Unknown);
            } else if indexed && !before {
                self.store(source, 0, &[destination, second]);
            } else {
                self.store(source, offset, &[destination, second]);
            }

            if indexed && let Held::Stack(address) = self.base(source) {
                self.set(source, Held::Stack(address + offset));
            }
        } else if Instruction::STORE.matches(word) {
            self.store(source, i64::from((word >> 10) & 0xfff) * 8, &[destination]);
        } else if Instruction::STORE_UNSCALED.matches(word) {
            let mut immediate = i64::from((word >> 12) & 0x1ff);

            if immediate & 0x100 != 0 {
                immediate -= 0x200;
            }

            self.store(source, immediate, &[destination]);
        } else if Instruction::LOAD.matches(word) {
            let value = self.load(source, i64::from((word >> 10) & 0xfff) * 8);
            self.set(destination, value);
        } else if Instruction::CALL.matches(word) {
            self.registers[..19].fill(Held::Unknown);
        } else if Instruction::STORE_WORD.matches(word)
            || Instruction::STORE_BYTE.matches(word)
            || Instruction::STORE_HALF.matches(word)
            || Instruction::BRANCH_IF.matches(word)
            || Instruction::COMPARE_AND_BRANCH.matches(word)
            || Instruction::BRANCH.matches(word)
            || Instruction::RETURN.matches(word)
        {
        } else if destination != STACK_POINTER {
            self.set(destination, Held::Unknown);
        }
    }

    fn argument(&self, index: usize) -> Held {
        match REGISTER_ARGUMENTS.get(index) {
            Some(register) => self.registers[*register],
            None => self
                .memory
                .get(&(self.stack_pointer + (index - REGISTER_ARGUMENTS.len()) as i64 * 8))
                .copied()
                .unwrap_or(Held::Unknown),
        }
    }

    fn field_offset(&self, value: Held) -> Option<u64> {
        match value {
            Held::Field(offset) => Some(offset),
            Held::Stack(address) => match self.memory.get(&address) {
                Some(Held::Field(offset)) => Some(*offset),
                _ => None,
            },
            _ => None,
        }
    }
}

fn debug_name<'a>(image: &Image<'a>, pointer: Held, length: Held) -> Option<&'a [u8]> {
    let (Held::Address(address), Held::Number(length)) = (pointer, length) else {
        return None;
    };

    image
        .bytes(address, length)
        .filter(|bytes| is_field_name(bytes))
}

fn listed_fields<'a>(image: &Image<'a>, tracker: &Tracker) -> Option<Vec<(&'a [u8], u64)>> {
    let (
        Held::Address(names),
        Held::Number(count),
        Held::Stack(values),
        Held::Number(values_count),
    ) = (
        tracker.registers[3],
        tracker.registers[4],
        tracker.registers[5],
        tracker.registers[6],
    )
    else {
        return None;
    };

    if count == 0 || count != values_count || count > 64 {
        return None;
    }

    (0..count)
        .map(|index| {
            let name = field_name(image, image.bytes(names + index * 16, 16)?)?;
            let value = tracker
                .memory
                .get(&(values + index as i64 * 16))
                .copied()
                .unwrap_or(Held::Unknown);
            Some((name, tracker.field_offset(value)?))
        })
        .collect()
}

fn argument_fields<'a>(image: &Image<'a>, tracker: &Tracker) -> Option<Vec<(&'a [u8], u64)>> {
    let mut fields = Vec::new();

    for field in 0..5 {
        let first = field * 4;
        let Some(name) = debug_name(image, tracker.argument(first), tracker.argument(first + 1))
        else {
            break;
        };
        fields.push((name, tracker.field_offset(tracker.argument(first + 2))?));
    }

    (!fields.is_empty()).then_some(fields)
}

fn debug_fields_at<'a>(
    image: &Image<'a>,
    words: &[[u8; 4]],
    reference: u64,
    name: u64,
    length: u64,
) -> Option<Vec<(&'a [u8], u64)>> {
    let text = image.text.addr;
    let start = image.function_start(reference).max(text);
    let first = usize::try_from((start - text) / 4).ok()?;
    let at = usize::try_from((reference - text) / 4).ok()?;

    if at < first || at - first > DEBUG_SCAN_LIMIT {
        return None;
    }

    let mut tracker = Tracker::new();

    let end = (at + DEBUG_CALL_WINDOW).min(words.len());

    for (index, bytes) in words.iter().enumerate().take(end).skip(first) {
        let word = u32::from_le_bytes(*bytes);
        let pc = text + index as u64 * 4;

        if index > at && Instruction::CALL.matches(word) {
            if tracker.registers[1] != Held::Address(name)
                || tracker.registers[2] != Held::Number(length)
            {
                return None;
            }

            return listed_fields(image, &tracker).or_else(|| argument_fields(image, &tracker));
        }

        tracker.step(pc, word);
    }

    None
}

type DebugFields<'a> = Vec<(&'a [u8], u64)>;

fn debug_formatter<'a>(image: &Image<'a>, name: &str) -> Option<(u64, DebugFields<'a>)> {
    let words = image.text_words()?;
    let mut targets = Vec::new();

    for section in &image.strings {
        needle_addresses(image, *section, name.as_bytes(), &mut targets);
    }

    let references = references_to(image, &targets);
    let text = image.text.addr;

    references.iter().find_map(|reference| {
        let index = usize::try_from((reference - text) / 4).ok()?;
        let target =
            decode_address_reference(words, index, u32::from_le_bytes(words[index]), text)?;
        let fields = debug_fields_at(image, words, *reference, target, name.len() as u64)?;
        let function = image
            .function_start(*reference)
            .checked_sub(image.text_base)?;

        Some((function, fields))
    })
}

pub fn debug_struct(view: &AstralImageView, name: &str) -> Option<Vec<(String, u64)>> {
    let image = parse(view)?;
    let (_, fields) = debug_formatter(&image, name)?;

    Some(
        fields
            .into_iter()
            .map(|(field, offset)| (String::from_utf8_lossy(field).into_owned(), offset))
            .collect(),
    )
}

const STRIDE_HOPS: usize = 3;
const VEC_HEAD_WORDS: usize = 64;
const MAX_WALKER_WORDS: usize = 4096;
const VEC_POINTER_OFFSET: i64 = 8;
const VEC_LENGTH_OFFSET: i64 = 16;
const DEBUG_VTABLE_FORMAT_SLOT: u64 = 24;
const LOAD_OPCODE_MASK: u32 = 0xffc0_0000;
const LOAD_X_UNSIGNED_OFFSET: u32 = 0xf940_0000;
const LOAD_PAIR_X_SIGNED_OFFSET: u32 = 0xa940_0000;
const ADD_X_IMMEDIATE: u32 = 0x9100_0000;
const POST_INDEX_MASK: u32 = 0xffe0_0c00;
const LOAD_X_POST_INDEX: u32 = 0xf840_0400;
const ARGUMENT_REGISTERS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VecWalker {
    pub function: u64,
    pub stride: u64,
}

fn function_body<'a>(image: &Image<'a>, offset: u64) -> &'a [[u8; 4]] {
    let Some(words) = image.text_words() else {
        return &[];
    };
    let start = image.text_base.wrapping_add(offset);
    let starts = image.decoded_starts.get_or_init(|| image.decode_starts());
    let end = starts
        .get(starts.partition_point(|known| *known <= start))
        .copied()
        .unwrap_or(image.text.addr + image.text.size);
    let first = start.saturating_sub(image.text.addr) / 4;
    let last = end.saturating_sub(image.text.addr) / 4;
    let first = usize::try_from(first).unwrap_or(usize::MAX);
    let last = usize::try_from(last)
        .unwrap_or(usize::MAX)
        .min(first.saturating_add(MAX_WALKER_WORDS));

    words.get(first..last.min(words.len())).unwrap_or(&[])
}

fn loads_from_argument(word: u32) -> Vec<(u32, i64)> {
    let base = (word >> 5) & 31;

    if base >= ARGUMENT_REGISTERS {
        return Vec::new();
    }

    if word & LOAD_OPCODE_MASK == LOAD_X_UNSIGNED_OFFSET {
        return vec![(base, i64::from((word >> 10) & 0xfff) * 8)];
    }

    if word & LOAD_OPCODE_MASK == LOAD_PAIR_X_SIGNED_OFFSET {
        let mut pair = i64::from((word >> 15) & 0x7f);

        if pair & 0x40 != 0 {
            pair -= 0x80;
        }

        return vec![(base, pair * 8), (base, pair * 8 + 8)];
    }

    Vec::new()
}

fn step_of(word: u32) -> Option<u64> {
    if word & LOAD_OPCODE_MASK == ADD_X_IMMEDIATE && (word >> 5) & 31 == word & 31 {
        return Some(u64::from((word >> 10) & 0xfff));
    }

    if word & POST_INDEX_MASK == LOAD_X_POST_INDEX {
        let step = (word >> 12) & 0x1ff;

        return (step & 0x100 == 0).then_some(u64::from(step));
    }

    None
}

fn walker_stride(body: &[[u8; 4]]) -> Option<u64> {
    let words: Vec<u32> = body.iter().map(|word| u32::from_le_bytes(*word)).collect();

    vec_stride(&words)
}

pub fn vec_stride(words: &[u32]) -> Option<u64> {
    let head: Vec<(u32, i64)> = words
        .iter()
        .take(VEC_HEAD_WORDS)
        .flat_map(|word| loads_from_argument(*word))
        .collect();
    let reads_vec = (0..ARGUMENT_REGISTERS).any(|register| {
        head.contains(&(register, VEC_POINTER_OFFSET))
            && head.contains(&(register, VEC_LENGTH_OFFSET))
    });

    if !reads_vec {
        return None;
    }

    let mut strides: Vec<u64> = words
        .iter()
        .filter_map(|word| step_of(*word))
        .filter(|stride| *stride >= 8 && stride % 8 == 0)
        .collect();
    strides.sort_unstable();
    strides.dedup();

    match strides.as_slice() {
        [stride] => Some(*stride),
        _ => None,
    }
}

fn referencing_functions(image: &Image, target: u64) -> Vec<u64> {
    let mut functions: Vec<u64> = references_to(image, &[target])
        .into_iter()
        .map(|pc| image.function_start(pc))
        .filter(|start| *start != 0)
        .map(|start| start - image.text_base)
        .collect();
    functions.sort_unstable();
    functions.dedup();

    functions
}

fn users_of(image: &Image, function: u64) -> Vec<u64> {
    let mut users = callers(image, function);

    for slot in pointer_to(image, function) {
        let slot = (slot as i64).wrapping_sub(image.slide) as u64;
        users.extend(referencing_functions(image, slot));
        users.extend(referencing_functions(
            image,
            slot.wrapping_sub(DEBUG_VTABLE_FORMAT_SLOT),
        ));
    }

    users.sort_unstable();
    users.dedup();

    users
}

fn vec_walkers_of(image: &Image, seeds: Vec<u64>) -> Vec<VecWalker> {
    let mut seen: std::collections::BTreeSet<u64> = seeds.iter().copied().collect();
    let mut level = seeds;

    for _ in 0..STRIDE_HOPS {
        level = level
            .iter()
            .flat_map(|function| users_of(image, *function))
            .filter(|caller| seen.insert(*caller))
            .collect();

        let found: Vec<VecWalker> = level
            .iter()
            .filter_map(|function| {
                walker_stride(function_body(image, *function)).map(|stride| VecWalker {
                    function: *function,
                    stride,
                })
            })
            .collect();

        if !found.is_empty() {
            return found;
        }
    }

    Vec::new()
}

pub fn vec_walkers(view: &AstralImageView, element: u64) -> Vec<VecWalker> {
    parse(view).map_or_else(Vec::new, |image| vec_walkers_of(&image, vec![element]))
}

pub fn debug_struct_stride(view: &AstralImageView, name: &str) -> Option<u64> {
    let image = parse(view)?;
    let (formatter, fields) = debug_formatter(&image, name)?;
    let widest = fields
        .iter()
        .map(|(_, offset)| *offset)
        .max()
        .unwrap_or_default();
    let walkers = vec_walkers_of(&image, vec![formatter]);
    let first = walkers.first()?.stride;

    (first > widest && walkers.iter().all(|walker| walker.stride == first)).then_some(first)
}
