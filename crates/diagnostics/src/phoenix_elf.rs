use super::build_expiry::{self, BUILD_EXPIRED_LOG, Code, RETURN_NOT_EXPIRING};
use super::phoenix_gate::{self, RETURN_TRUE};

pub const LIBRARIES: [&str; 2] = ["libapp.so", "liblibdiscord_wasm_host.so"];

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

const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];
const NOP: [u8; 4] = [0x1f, 0x20, 0x03, 0xd5];
const GRANT_MOVE: u32 = 0x5280_0048;
const GRANT_STORE: u32 = 0x3900_0008;
const ADRP_MASK: u32 = 0x9f00_0000;
const ADRP_OPCODE: u32 = 0x9000_0000;
const ADD_IMMEDIATE_MASK: u32 = 0xffc0_0000;
const ADD_IMMEDIATE_OPCODE: u32 = 0x9100_0000;
const CONDITIONAL_BRANCH_MASK: u32 = 0xff00_0010;
const CONDITIONAL_BRANCH_OPCODE: u32 = 0x5400_0000;

struct Elf<'a> {
    data: &'a [u8],
    sections: Vec<(String, u64, u64, u64)>,
}

impl<'a> Elf<'a> {
    fn parse(data: &'a [u8]) -> Result<Elf<'a>, String> {
        let shoff = little64(data, 40).ok_or("truncated ELF")? as usize;
        let shentsize = little16(data, 58).ok_or("truncated ELF")? as usize;
        let shnum = little16(data, 60).ok_or("truncated ELF")? as usize;
        let shstrndx = little16(data, 62).ok_or("truncated ELF")? as usize;

        if shentsize < 64 || shstrndx >= shnum {
            return Err("invalid ELF section table".into());
        }

        let section = |index: usize| -> Option<(u32, u64, u64, u64)> {
            let base = shoff.checked_add(index.checked_mul(shentsize)?)?;
            Some((
                little32(data, base)?,
                little64(data, base + 16)?,
                little64(data, base + 24)?,
                little64(data, base + 32)?,
            ))
        };

        let (_, _, offset, size) = section(shstrndx).ok_or("no section string table")?;
        let strings = data
            .get(
                offset as usize
                    ..offset.checked_add(size).ok_or("invalid ELF string table")? as usize,
            )
            .ok_or("truncated ELF string table")?;
        let mut sections = Vec::new();

        for index in 0..shnum {
            let (name_off, addr, offset, size) =
                section(index).ok_or("truncated section header")?;
            let name = strings
                .get(name_off as usize..)
                .ok_or("invalid ELF section name")?;
            let end = name
                .iter()
                .position(|byte| *byte == 0)
                .ok_or("unterminated ELF section name")?;
            let name = String::from_utf8_lossy(&name[..end]).into_owned();

            let end = offset.checked_add(size).ok_or("invalid ELF section size")?;
            addr.checked_add(size)
                .ok_or("invalid ELF section address")?;

            if little32(data, shoff + index * shentsize + 4) != Some(8)
                && data.get(offset as usize..end as usize).is_none()
            {
                return Err("ELF section exceeds the file".into());
            }

            sections.push((name, addr, offset, size));
        }

        Ok(Elf { data, sections })
    }

    fn section(&self, name: &str) -> Option<(u64, u64, u64)> {
        self.sections
            .iter()
            .find(|(section, ..)| section == name)
            .map(|(_, addr, offset, size)| (*addr, *offset, *size))
    }

    fn function_starts(&self) -> Vec<u64> {
        let Some((addr, offset, size)) = self.section(".eh_frame_hdr") else {
            return Vec::new();
        };

        let base = offset as usize;

        if !self
            .data
            .get(base..)
            .is_some_and(|table| table.starts_with(&[1, 0x1b, 3, 0x3b]))
        {
            return Vec::new();
        }

        let Some(count) = little32(self.data, base + 8) else {
            return Vec::new();
        };

        if 12 + u64::from(count) * 8 > size {
            return Vec::new();
        }

        let mut starts = Vec::new();

        for index in 0..count as usize {
            let entry = base + 12 + index * 8;

            let Some(relative) = little32(self.data, entry) else {
                break;
            };

            starts.push(addr.wrapping_add(i64::from(relative as i32) as u64));
        }

        starts.sort_unstable();
        starts.dedup();

        starts
    }

    fn literal_addresses(&self, needle: &[u8]) -> Vec<u64> {
        let mut found = Vec::new();

        for name in [".rodata", ".data.rel.ro"] {
            let Some((addr, offset, size)) = self.section(name) else {
                continue;
            };

            let Some(bytes) = self.data.get(offset as usize..(offset + size) as usize) else {
                continue;
            };

            found.extend(
                bytes
                    .windows(needle.len())
                    .enumerate()
                    .filter(|(_, window)| *window == needle)
                    .map(|(at, _)| addr + at as u64),
            );
        }

        found
    }

    fn build_expiry_offset(&self) -> Option<usize> {
        let literals = self.literal_addresses(BUILD_EXPIRED_LOG);

        if literals.is_empty() {
            return None;
        }

        let (addr, offset, size) = self.section(".text")?;
        let starts = self.function_starts();

        let code = Code {
            bytes: self.data.get(offset as usize..(offset + size) as usize)?,
            address: addr,
            starts: &starts,
        };

        let state = build_expiry::locate(&code, &literals)?;

        usize::try_from(offset + (state - addr)).ok()
    }

    fn string_addresses(&self) -> Vec<u64> {
        let mut found = Vec::new();

        for name in [".rodata", ".data.rel.ro"] {
            if let Some((addr, offset, size)) = self.section(name)
                && let Some(bytes) = self.data.get(offset as usize..(offset + size) as usize)
            {
                found.extend(
                    phoenix_gate::experiment_offsets(bytes).map(|offset| addr + offset as u64),
                );
            }
        }

        found
    }

    fn evaluators(&self) -> Result<Vec<u64>, String> {
        let targets = self.string_addresses();

        if targets.is_empty() {
            return Ok(Vec::new());
        }

        if self.data.get(0..6) != Some(&[0x7f, b'E', b'L', b'F', 2, 1])
            || little16(self.data, 18) != Some(183)
        {
            return Err("Phoenix access gate requires a little-endian arm64 ELF".into());
        }

        let mut descriptors = Vec::new();

        if let Some((addr, offset, size)) = self.section(".data.rel.ro") {
            let bytes = self
                .data
                .get(offset as usize..(offset + size) as usize)
                .ok_or("truncated .data.rel.ro")?;

            for (index, pointer) in bytes.as_chunks::<8>().0.iter().enumerate() {
                if targets.contains(&u64::from_le_bytes(*pointer)) {
                    descriptors.push(addr + index as u64 * 8);
                }
            }
        }

        if let Some((_, offset, size)) = self.section(".rela.dyn") {
            let relocations = self
                .data
                .get(offset as usize..(offset + size) as usize)
                .ok_or("truncated relocations")?;

            for (address, addend) in decode_relocation_addends(relocations)? {
                if targets.contains(&addend) {
                    descriptors.push(address);
                }
            }
        }

        let (addr, offset, size) = self.section(".text").ok_or("no .text section")?;
        let code = self
            .data
            .get(offset as usize..(offset + size) as usize)
            .ok_or("truncated .text")?;

        phoenix_gate::evaluators(code, addr, &self.function_starts(), &descriptors)
            .or_else(|_| phoenix_gate::referencing_evaluators(code, addr, &targets, &descriptors))
    }

    fn gate_sites(&self) -> Result<(Vec<u64>, Vec<u64>), String> {
        if let Ok(evaluators) = self.evaluators()
            && !evaluators.is_empty()
        {
            return Ok((evaluators, Vec::new()));
        }

        Ok((Vec::new(), self.inline_grant_branches()?))
    }

    fn inline_grant_branches(&self) -> Result<Vec<u64>, String> {
        let targets = self.string_addresses();

        if targets.is_empty() {
            return Ok(Vec::new());
        }

        let (addr, offset, size) = self.section(".text").ok_or("no .text section")?;
        let code = self
            .data
            .get(offset as usize..(offset + size) as usize)
            .ok_or("truncated .text")?;

        find_inline_grant(code, addr, &targets)
    }
}

fn find_inline_grant(code: &[u8], addr: u64, targets: &[u64]) -> Result<Vec<u64>, String> {
    let words = code.as_chunks::<4>().0;

    let word =
        |index: usize| -> Option<u32> { words.get(index).map(|bytes| u32::from_le_bytes(*bytes)) };

    let va = |index: usize| -> u64 { addr + index as u64 * 4 };

    let mut string_refs = Vec::new();

    for index in 0..words.len() {
        let Some((reg, page)) = adrp_target(word(index), va(index)) else {
            continue;
        };

        let Some(full) = add_immediate(word(index + 1), reg, page) else {
            continue;
        };

        if targets.contains(&full) {
            string_refs.push(va(index));
        }
    }

    if string_refs.is_empty() {
        return Ok(Vec::new());
    }

    let mut branches = Vec::new();

    for index in 0..words.len() {
        let Some(destination) = branch_eq_target(word(index), va(index)) else {
            continue;
        };

        if !string_refs.contains(&destination) {
            continue;
        }

        if word(index + 1) != Some(GRANT_MOVE) {
            continue;
        }

        if !(2..=5).any(|ahead| matches!(word(index + ahead), Some(stored) if stored & 0xffc0_001f == GRANT_STORE)) {
            continue;
        }

        branches.push(va(index));
    }

    branches.dedup();

    if branches.len() > 1 {
        return Err(format!(
            "Phoenix access gate matched {} inline grant branches",
            branches.len()
        ));
    }

    Ok(branches)
}

fn adrp_target(word: Option<u32>, address: u64) -> Option<(u32, u64)> {
    let word = word?;

    if word & ADRP_MASK != ADRP_OPCODE {
        return None;
    }

    let immlo = (word >> 29) & 0x3;
    let immhi = (word >> 5) & 0x7ffff;
    let raw = i64::from(immhi << 2 | immlo);
    let page = (address & !0xfff).wrapping_add((((raw << 43) >> 43) << 12) as u64);

    Some((word & 0x1f, page))
}

fn add_immediate(word: Option<u32>, register: u32, base: u64) -> Option<u64> {
    let word = word?;

    if word & ADD_IMMEDIATE_MASK != ADD_IMMEDIATE_OPCODE
        || word & 0x1f != register
        || (word >> 5) & 0x1f != register
    {
        return None;
    }

    Some(base.wrapping_add(u64::from((word >> 10) & 0xfff)))
}

fn branch_eq_target(word: Option<u32>, address: u64) -> Option<u64> {
    let word = word?;

    if word & CONDITIONAL_BRANCH_MASK != CONDITIONAL_BRANCH_OPCODE || word & 0xf != 0 {
        return None;
    }

    let raw = i64::from((word >> 5) & 0x7ffff);

    Some(address.wrapping_add((((raw << 45) >> 45) * 4) as u64))
}

fn little16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset.checked_add(2)?)?.try_into().ok()?,
    ))
}

pub fn patch_access_gate(mut data: Vec<u8>) -> Result<Vec<u8>, String> {
    if data.get(0..4) != Some(&ELF_MAGIC) {
        return Err("liblibdiscord_wasm_host.so is not an ELF object".into());
    }

    let (evaluators, branches) = Elf::parse(&data)?.gate_sites()?;

    for evaluator in evaluators {
        let (addr, offset, size) = Elf::parse(&data)?
            .section(".text")
            .ok_or("no .text section")?;

        if evaluator < addr || evaluator >= addr + size {
            return Err(format!(
                "access gate evaluator {evaluator:#x} is outside .text"
            ));
        }

        let at = (offset + (evaluator - addr)) as usize;
        data.get_mut(at..at + RETURN_TRUE.len())
            .ok_or_else(|| format!("access gate evaluator at {at:#x} runs past the file"))?
            .copy_from_slice(&RETURN_TRUE);
    }

    if let Some(at) = Elf::parse(&data)?.build_expiry_offset()
        && let Some(slot) = data.get_mut(at..at + RETURN_NOT_EXPIRING.len())
    {
        slot.copy_from_slice(&RETURN_NOT_EXPIRING);
    }

    for branch in branches {
        let (addr, offset, size) = Elf::parse(&data)?
            .section(".text")
            .ok_or("no .text section")?;

        if branch < addr || branch >= addr + size {
            return Err(format!("inline grant branch {branch:#x} is outside .text"));
        }

        let at = (offset + (branch - addr)) as usize;
        data.get_mut(at..at + NOP.len())
            .ok_or_else(|| format!("inline grant branch at {at:#x} runs past the file"))?
            .copy_from_slice(&NOP);
    }

    Ok(data)
}

pub fn build_expiry_offset(data: &[u8]) -> Option<usize> {
    if data.get(0..4) != Some(&ELF_MAGIC) {
        return None;
    }

    Elf::parse(data).ok()?.build_expiry_offset()
}

pub fn opens_access_gate(data: &[u8]) -> bool {
    data.get(0..4) == Some(&ELF_MAGIC)
        && Elf::parse(data)
            .and_then(|elf| elf.gate_sites())
            .map(|(evaluators, branches)| !evaluators.is_empty() || !branches.is_empty())
            .unwrap_or(false)
}

pub struct Placed {
    pub sections: Vec<(String, u64, u64, u64)>,
    pub pointers: Vec<(u64, u64)>,
}

pub fn placed(data: &[u8]) -> Option<Placed> {
    if data.get(0..4) != Some(&ELF_MAGIC) {
        return None;
    }

    let elf = Elf::parse(data).ok()?;
    let pointers = elf
        .section(".rela.dyn")
        .and_then(|(_, offset, size)| data.get(offset as usize..offset.checked_add(size)? as usize))
        .and_then(|bytes| decode_relocation_addends(bytes).ok())
        .unwrap_or_default();

    Some(Placed {
        sections: elf.sections,
        pointers,
    })
}

fn signed_leb(bytes: &[u8], cursor: &mut usize) -> Result<i64, String> {
    let mut value = 0u64;
    let mut shift = 0;

    loop {
        let byte = *bytes.get(*cursor).ok_or("truncated packed relocation")?;
        *cursor += 1;

        if shift >= 64 {
            return Err("packed relocation integer overflow".into());
        }

        value |= u64::from(byte & 0x7f) << shift;
        shift += 7;

        if byte & 0x80 == 0 {
            if shift < 64 && byte & 0x40 != 0 {
                value |= u64::MAX << shift;
            }

            return Ok(value as i64);
        }
    }
}

fn decode_relocation_addends(bytes: &[u8]) -> Result<Vec<(u64, u64)>, String> {
    if !bytes.starts_with(b"APS2") {
        if !bytes.len().is_multiple_of(24) {
            return Err("truncated ELF relocations".into());
        }

        return Ok(bytes
            .as_chunks::<24>()
            .0
            .iter()
            .filter_map(|entry| {
                (little64(entry, 8)? as u32 == 1027)
                    .then_some((little64(entry, 0)?, little64(entry, 16)?))
            })
            .collect());
    }

    let mut cursor = 4;
    let mut remaining = signed_leb(bytes, &mut cursor)?;
    let mut address = signed_leb(bytes, &mut cursor)?;
    let mut addend = 0i64;

    if remaining < 0 || remaining as usize > bytes.len() * 16 {
        return Err("invalid packed relocation count".into());
    }

    let mut found = Vec::new();

    while remaining > 0 {
        let count = signed_leb(bytes, &mut cursor)?;
        let flags = signed_leb(bytes, &mut cursor)?;

        if count <= 0 || count > remaining || flags & !15 != 0 || flags & 4 != 0 && flags & 8 == 0 {
            return Err("invalid packed relocation group".into());
        }

        let delta = if flags & 2 != 0 {
            signed_leb(bytes, &mut cursor)?
        } else {
            0
        };

        let info = if flags & 1 != 0 {
            signed_leb(bytes, &mut cursor)?
        } else {
            0
        };

        let increment = if flags & 12 == 12 {
            signed_leb(bytes, &mut cursor)?
        } else {
            0
        };

        for _ in 0..count {
            address = address
                .checked_add(if flags & 2 != 0 {
                    delta
                } else {
                    signed_leb(bytes, &mut cursor)?
                })
                .ok_or("relocation address overflow")?;

            let info = if flags & 1 != 0 {
                info
            } else {
                signed_leb(bytes, &mut cursor)?
            };

            if flags & 8 == 0 {
                addend = 0;
            } else {
                addend = addend
                    .checked_add(if flags & 4 != 0 {
                        increment
                    } else {
                        signed_leb(bytes, &mut cursor)?
                    })
                    .ok_or("relocation addend overflow")?;
            }

            if info as u32 == 1027 {
                found.push((address as u64, addend as u64));
            }
        }

        remaining -= count;
    }

    Ok(found)
}

#[derive(Clone)]
pub struct GateSite {
    pub address: u64,
    pub original: [u8; 32],
    pub code: [u8; 8],
}

pub fn patch_plan(data: &[u8]) -> Result<Vec<GateSite>, String> {
    if data.get(0..4) != Some(&ELF_MAGIC) {
        return Err("Phoenix host is not an ELF object".into());
    }

    let elf = Elf::parse(data)?;
    let mut entries: Vec<(u64, [u8; 8])> = elf
        .evaluators()?
        .into_iter()
        .map(|entry| (entry, RETURN_TRUE))
        .collect();
    let (address, offset, size) = elf.section(".text").ok_or("no .text section")?;

    if let Some(at) = elf.build_expiry_offset() {
        entries.push((address + (at as u64 - offset), RETURN_NOT_EXPIRING));
    }

    entries
        .into_iter()
        .map(|(entry, code)| {
            let relative = entry
                .checked_sub(address)
                .filter(|relative| relative.checked_add(32).is_some_and(|end| end <= size))
                .ok_or("Phoenix evaluator is outside .text")?;
            let at = (offset + relative) as usize;
            let original = data
                .get(at..at + 32)
                .ok_or("truncated Phoenix evaluator")?
                .try_into()
                .map_err(|_| "invalid Phoenix evaluator")?;
            Ok(GateSite {
                address: entry,
                original,
                code,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_grouped_android_decode_relocation_addends() {
        let mut bytes = b"APS2".to_vec();
        bytes.extend([2, 0, 2, 15, 8, 0x83, 8, 0xe4, 0]);
        assert_eq!(
            decode_relocation_addends(&bytes).unwrap(),
            vec![(8, 100), (16, 200)]
        );
    }

    #[test]
    fn rejects_invalid_packed_relocation_groups() {
        for data in [
            b"APS2".as_slice(),
            b"APS2\x01\x00\x00\x00",
            b"APS2\x01\x00\x02\x0f",
        ] {
            assert!(decode_relocation_addends(data).is_err());
        }
    }

    #[test]
    fn truncated_elf_is_rejected_without_reading_outside_the_file() {
        for size in 0..128 {
            assert!(patch_plan(&vec![0; size]).is_err());
        }
    }

    fn library_with(name: &[u8], kind: u32, addr: u64, offset: u64, size: u64) -> Vec<u8> {
        let mut data = vec![0u8; 64];
        data[..6].copy_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1]);
        data[18] = 183;
        data[40] = 64;
        data[58] = 64;
        data[60] = 2;
        let names = 64 + 2 * 64;

        for (kind, addr, offset, size) in [
            (3, 0, names as u64, name.len() as u64 + 1),
            (kind, addr, offset, size),
        ] {
            let mut header = [0u8; 64];
            header[4..8].copy_from_slice(&u32::to_le_bytes(kind));
            header[16..24].copy_from_slice(&u64::to_le_bytes(addr));
            header[24..32].copy_from_slice(&u64::to_le_bytes(offset));
            header[32..40].copy_from_slice(&u64::to_le_bytes(size));
            data.extend(header);
        }

        data.extend(name);
        data.push(0);

        data
    }

    #[test]
    fn sections_past_the_end_of_memory_are_rejected() {
        const NOTHING_STORED: u32 = 8;

        for name in [b".rodata".as_slice(), b".eh_frame_hdr", b".text"] {
            for (kind, addr, offset, size) in [
                (1, u64::MAX, 64, 64),
                (NOTHING_STORED, 0, u64::MAX, 8),
                (NOTHING_STORED, 0, u64::MAX, 0),
                (NOTHING_STORED, 0, 1 << 40, 8),
            ] {
                let data = library_with(name, kind, addr, offset, size);
                assert!(!opens_access_gate(&data));
                assert_eq!(build_expiry_offset(&data), None);
                let _ = patch_plan(&data);
                let _ = patch_access_gate(data);
            }
        }
    }

    #[test]
    fn decodes_the_resolver_string_reference() {
        assert_eq!(
            adrp_target(Some(0x90ff_05a1), 0x0219_4f40),
            Some((1, 0x248_000))
        );
        assert_eq!(
            add_immediate(Some(0x9104_b021), 1, 0x248_000),
            Some(0x248_12c)
        );
        assert_eq!(add_immediate(Some(0x9104_b021), 2, 0x248_000), None);
    }

    #[test]
    fn decodes_the_grant_skip_branch() {
        assert_eq!(
            branch_eq_target(Some(0x5400_0140), 0x0219_4f18),
            Some(0x0219_4f40)
        );
        assert_eq!(branch_eq_target(Some(0x5400_0141), 0x0219_4f18), None);
        assert_eq!(branch_eq_target(Some(0x1400_0001), 0x0219_4f18), None);
    }

    #[test]
    fn locates_the_inline_grant_branch() {
        let addr = 0x0219_4f18_u64;
        let mut words = [0xd503_201fu32; 12];
        words[0] = 0x5400_0140;
        words[1] = GRANT_MOVE;
        words[2] = 0xf900_067f;
        words[3] = 0x3900_0268;
        words[10] = 0x90ff_05a1;
        words[11] = 0x9104_b021;

        let code: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();

        assert_eq!(
            find_inline_grant(&code, addr, &[0x248_12c]).unwrap(),
            vec![addr]
        );
        assert!(
            find_inline_grant(&code, addr, &[0x999_000])
                .unwrap()
                .is_empty()
        );
    }
}
