pub const LOAD_DYLIB: u32 = 0xc;
pub const LOAD_WEAK_DYLIB: u32 = 0x8000_0018;
pub const ID_DYLIB: u32 = 0xd;
pub const CPU_ARM64: u32 = 0x0100_000c;
pub const TYPE_DYLIB: u32 = 6;
const SEGMENT_64: u32 = 0x19;
const RPATH: u32 = 0x8000_001c;
const ENCRYPTION_INFO: u32 = 0x21;
const ENCRYPTION_INFO_64: u32 = 0x2c;
const FAT_MAGIC: u32 = 0xcafe_babe;
const FAT_MAGIC_64: u32 = 0xcafe_babf;
const RPATH_COMMAND: usize = 12;
const CHAINED_FIXUPS: u32 = 0x8000_0034;
const DYLIB_LOADS: [u32; 4] = [LOAD_DYLIB, LOAD_WEAK_DYLIB, 0x8000_001f, 0x8000_0023];
const IMPORT: u32 = 1;
const IMPORT_ADDEND: u32 = 2;
const IMPORT_ADDEND64: u32 = 3;
const CPU_SUBTYPE_MASK: u32 = 0x00ff_ffff;
const CPU_SUBTYPE_ARM64_ALL: u32 = 0;
const CODE_SIGNATURE: u32 = 0x1d;
const MAGIC_64: u32 = 0xfeed_facf;
const MAGIC_32: u32 = 0xfeed_face;
const HEADER_64: usize = 32;
const HEADER_32: usize = 28;
const DYLIB_COMMAND: usize = 24;
const SUPER_BLOB: u32 = 0xfade_0cc0;
const ENTITLEMENTS_BLOB: u32 = 0xfade_7171;
const ENTITLEMENTS_SLOT: u32 = 5;
const APP_GROUPS: &str = "com.apple.security.application-groups";
const SYMBOL_TABLE: u32 = 0x2;
const NLIST_64: usize = 16;
const SYMBOL_EXTERNAL: u8 = 0x01;
const SYMBOL_STAB: u8 = 0xe0;
const SYMBOL_TYPE: u8 = 0x0e;
const SYMBOL_IN_SECTION: u8 = 0x0e;

pub struct MachO<'a> {
    pub data: &'a [u8],
    pub is_64: bool,
    pub cpu: u32,
    pub file_type: u32,
    pub command_count: u32,
    pub commands_size: u32,
    pub loads: Vec<&'a [u8]>,
}

fn little(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn big(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub fn parse(data: &[u8]) -> Result<MachO<'_>, String> {
    let header = match little(data, 0) {
        Some(MAGIC_64) => HEADER_64,
        Some(MAGIC_32) => HEADER_32,
        _ => return Err("not a little-endian thin Mach-O".into()),
    };

    let field = |offset| little(data, offset).ok_or("truncated Mach-O header");
    let command_count = field(16)?;
    let commands_size = field(20)?;
    let end = header + commands_size as usize;

    if end > data.len() {
        return Err("Mach-O load commands run past the file".into());
    }

    let mut loads = Vec::new();
    let mut offset = header;

    for _ in 0..command_count {
        let size = little(data, offset + 4).ok_or("truncated load command")? as usize;

        if size < 8 || offset + size > end {
            return Err("invalid load command size".into());
        }

        loads.push(&data[offset..offset + size]);
        offset += size;
    }

    Ok(MachO {
        data,
        is_64: header == HEADER_64,
        cpu: field(4)?,
        file_type: field(12)?,
        command_count,
        commands_size,
        loads,
    })
}

fn command(raw: &[u8]) -> u32 {
    little(raw, 0).unwrap_or(0)
}

fn dylib_name(raw: &[u8], kinds: &[u32]) -> Option<String> {
    if raw.len() < DYLIB_COMMAND || !kinds.contains(&command(raw)) {
        return None;
    }

    let name = raw.get(little(raw, 8)? as usize..)?;
    let end = name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name.len());

    Some(String::from_utf8_lossy(&name[..end]).into_owned())
}

impl<'a> MachO<'a> {
    pub fn loaded_dylibs(&self) -> Vec<String> {
        self.loads
            .iter()
            .filter_map(|raw| dylib_name(raw, &[LOAD_DYLIB, LOAD_WEAK_DYLIB]))
            .collect()
    }

    pub fn rpaths(&self) -> Vec<String> {
        self.loads
            .iter()
            .filter(|raw| command(raw) == RPATH)
            .filter_map(|raw| {
                let name = raw.get(little(raw, 8)? as usize..)?;
                let end = name
                    .iter()
                    .position(|byte| *byte == 0)
                    .unwrap_or(name.len());
                Some(String::from_utf8_lossy(&name[..end]).into_owned())
            })
            .collect()
    }

    pub fn is_encrypted(&self) -> bool {
        self.loads.iter().any(|raw| {
            [ENCRYPTION_INFO, ENCRYPTION_INFO_64].contains(&command(raw))
                && little(raw, 16).is_some_and(|crypt_id| crypt_id != 0)
        })
    }

    pub fn loads_dylib(&self, name: &str) -> bool {
        self.loads.iter().any(|raw| {
            dylib_name(raw, &[LOAD_DYLIB, LOAD_WEAK_DYLIB, ID_DYLIB]).as_deref() == Some(name)
        })
    }

    pub fn first_section_offset(&self) -> u32 {
        let mut first = u32::MAX;

        for raw in self.loads.iter().filter(|raw| command(raw) == SEGMENT_64) {
            let count = little(raw, 64).unwrap_or(0) as usize;

            for index in 0..count {
                if let Some(offset) = little(raw, 72 + index * 80 + 48)
                    && offset != 0
                    && offset < first
                {
                    first = offset;
                }
            }
        }

        first
    }

    fn code_signature(&self) -> Option<&'a [u8]> {
        let raw = self
            .loads
            .iter()
            .find(|raw| raw.len() >= 16 && command(raw) == CODE_SIGNATURE)?;
        let offset = little(raw, 8)? as usize;
        let size = little(raw, 12)? as usize;

        self.data.get(offset..offset.checked_add(size)?)
    }
}

pub fn code_signature_blob(data: &[u8]) -> Option<&[u8]> {
    parse(data).ok()?.code_signature()
}

pub fn code_directory(data: &[u8]) -> Option<Vec<u8>> {
    let thin = thin_arm64(data);
    let signature = code_signature_blob(&thin)?;
    let count = big(signature, 8)? as usize;

    (0..count).find_map(|index| {
        let entry = 12 + index * 8;

        if big(signature, entry)? != 0 {
            return None;
        }

        let start = big(signature, entry + 4)? as usize;
        let length = big(signature, start + 4)? as usize;
        signature
            .get(start..start.checked_add(length)?)
            .map(<[u8]>::to_vec)
    })
}

pub fn loads_dylib(data: &[u8], name: &str) -> bool {
    parse(data).is_ok_and(|file| file.loads_dylib(name))
}

fn weak_dylib_command(name: &str) -> Vec<u8> {
    let size = (DYLIB_COMMAND + name.len() + 1 + 7) & !7;
    let mut command = vec![0u8; size];

    for (index, value) in [
        LOAD_WEAK_DYLIB,
        size as u32,
        DYLIB_COMMAND as u32,
        2,
        0x10000,
        0x10000,
    ]
    .into_iter()
    .enumerate()
    {
        command[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }

    command[DYLIB_COMMAND..DYLIB_COMMAND + name.len()].copy_from_slice(name.as_bytes());

    command
}

fn rpath_command(path: &str) -> Vec<u8> {
    let size = (RPATH_COMMAND + path.len() + 1 + 7) & !7;
    let mut command = vec![0u8; size];

    for (index, value) in [RPATH, size as u32, RPATH_COMMAND as u32]
        .into_iter()
        .enumerate()
    {
        command[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }

    command[RPATH_COMMAND..RPATH_COMMAND + path.len()].copy_from_slice(path.as_bytes());

    command
}

fn thin_64(data: &[u8]) -> Result<MachO<'_>, String> {
    let file = parse(data).map_err(|error| format!("binary is not a thin Mach-O: {error}"))?;

    if !file.is_64 {
        return Err("binary is not a little-endian 64-bit Mach-O".into());
    }

    Ok(file)
}

pub fn add_weak_dylib(data: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let file = thin_64(data)?;

    if file.loads_dylib(name) {
        return Ok(data.to_vec());
    }

    insert_command(data, &file, &weak_dylib_command(name))
}

pub fn weaken_dylib(data: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let file = thin_64(data)?;
    let offset = file
        .loads
        .iter()
        .find(|raw| dylib_name(raw, &[LOAD_DYLIB]).is_some_and(|loaded| loaded == name))
        .map(|raw| raw.as_ptr() as usize - file.data.as_ptr() as usize)
        .ok_or_else(|| format!("the binary does not load {name}"))?;
    let ordinal = file
        .loads
        .iter()
        .filter(|raw| DYLIB_LOADS.contains(&command(raw)))
        .position(|raw| dylib_name(raw, &DYLIB_LOADS).is_some_and(|loaded| loaded == name))
        .map(|index| index + 1)
        .ok_or_else(|| format!("the binary does not load {name}"))?;
    let fixups = file
        .loads
        .iter()
        .find(|raw| command(raw) == CHAINED_FIXUPS)
        .and_then(|raw| little(raw, 8))
        .ok_or("the binary has no chained fixups to mark weak")? as usize;
    let mut patched = file.data.to_vec();
    patched[offset..offset + 4].copy_from_slice(&LOAD_WEAK_DYLIB.to_le_bytes());
    weaken_imports(&mut patched, fixups, ordinal)?;

    Ok(patched)
}

fn weaken_imports(data: &mut [u8], fixups: usize, ordinal: usize) -> Result<(), String> {
    let field = |offset: usize| little(data, fixups + offset).ok_or("truncated chained fixups");
    let imports = fixups + field(8)? as usize;
    let count = field(16)? as usize;

    let (width, ordinal_bits, weak_bit) = match field(20)? {
        IMPORT | IMPORT_ADDEND => (4, 8, 8),
        IMPORT_ADDEND64 => (8, 16, 16),
        format => return Err(format!("unknown chained import format {format}")),
    };

    let mask = (1u64 << ordinal_bits) - 1;

    for index in 0..count {
        let start = imports + index * width;
        let bytes = data
            .get_mut(start..start + width)
            .ok_or("chained imports run past the file")?;
        let mut value = [0u8; 8];
        value[..width].copy_from_slice(bytes);
        let entry = u64::from_le_bytes(value);

        if entry & mask == ordinal as u64 {
            bytes.copy_from_slice(&(entry | 1 << weak_bit).to_le_bytes()[..width]);
        }
    }

    Ok(())
}

pub fn add_rpath(data: &[u8], path: &str) -> Result<Vec<u8>, String> {
    let file = thin_64(data)?;

    if file.rpaths().iter().any(|existing| existing == path) {
        return Ok(data.to_vec());
    }

    insert_command(data, &file, &rpath_command(path))
}

fn insert_command(data: &[u8], file: &MachO, command: &[u8]) -> Result<Vec<u8>, String> {
    let end = HEADER_64 + file.commands_size as usize;
    let command_end = end + command.len();

    if command_end > file.first_section_offset() as usize || command_end > data.len() {
        return Err("binary has no room for another load command".into());
    }

    if data[end..command_end].iter().any(|byte| *byte != 0) {
        return Err("binary has data after its load commands".into());
    }

    let mut patched = data.to_vec();
    patched[end..command_end].copy_from_slice(command);
    patched[16..20].copy_from_slice(&(file.command_count + 1).to_le_bytes());
    patched[20..24].copy_from_slice(&(file.commands_size + command.len() as u32).to_le_bytes());

    Ok(patched)
}

fn entitlements(signature: &[u8], offset: usize) -> Option<&[u8]> {
    let blob = signature.get(offset..)?;

    if big(blob, 0)? != ENTITLEMENTS_BLOB {
        return None;
    }

    let length = big(blob, 4)? as usize;

    if length < 8 {
        return None;
    }

    blob.get(8..length)
}

pub fn entitlement_dictionary(data: &[u8]) -> Option<plist::Dictionary> {
    let file = parse(data).ok()?;
    let signature = file.code_signature()?;

    if big(signature, 0) != Some(SUPER_BLOB) {
        return None;
    }

    let count = big(signature, 8).unwrap_or(0) as usize;

    for index in 0..count {
        let entry = 12 + index * 8;

        if big(signature, entry)? != ENTITLEMENTS_SLOT {
            continue;
        }

        let blob = big(signature, entry + 4)
            .and_then(|offset| entitlements(signature, offset as usize))?;
        return match plist::Value::from_reader(std::io::Cursor::new(blob)) {
            Ok(plist::Value::Dictionary(values)) => Some(values),
            _ => None,
        };
    }

    None
}

pub fn app_groups(data: &[u8]) -> Vec<String> {
    entitlement_dictionary(data)
        .and_then(|values| {
            values
                .get(APP_GROUPS)
                .and_then(plist::Value::as_array)
                .cloned()
        })
        .map(|groups| {
            groups
                .iter()
                .filter_map(plist::Value::as_string)
                .filter(|group| !group.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub fn is_encrypted(data: &[u8]) -> bool {
    parse(&thin_arm64(data)).is_ok_and(|file| file.is_encrypted())
}

fn fat_slices(data: &[u8]) -> Option<Vec<(u32, u32, usize, usize)>> {
    let wide = match big(data, 0)? {
        FAT_MAGIC => false,
        FAT_MAGIC_64 => true,
        _ => return None,
    };

    let count = big(data, 4)? as usize;
    let stride = if wide { 32 } else { 20 };

    (0..count)
        .map(|index| {
            let entry = 8 + index * stride;
            let cpu = big(data, entry)?;
            let subtype = big(data, entry + 4)? & CPU_SUBTYPE_MASK;

            let (offset, size) = if wide {
                (
                    u64::from(big(data, entry + 8)?) << 32 | u64::from(big(data, entry + 12)?),
                    u64::from(big(data, entry + 16)?) << 32 | u64::from(big(data, entry + 20)?),
                )
            } else {
                (
                    u64::from(big(data, entry + 8)?),
                    u64::from(big(data, entry + 12)?),
                )
            };

            Some((
                cpu,
                subtype,
                usize::try_from(offset).ok()?,
                usize::try_from(size).ok()?,
            ))
        })
        .collect()
}

pub fn thin_arm64(data: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let Some(slices) = fat_slices(data) else {
        return std::borrow::Cow::Borrowed(data);
    };

    slices
        .into_iter()
        .filter(|(cpu, subtype, _, _)| *cpu == CPU_ARM64 && *subtype == CPU_SUBTYPE_ARM64_ALL)
        .find_map(|(_, _, offset, size)| data.get(offset..offset.checked_add(size)?))
        .map_or(std::borrow::Cow::Borrowed(data), |slice| {
            std::borrow::Cow::Owned(slice.to_vec())
        })
}

fn symbol_name(strings: &[u8], offset: usize) -> Option<String> {
    let rest = strings.get(offset..)?;
    let end = rest.iter().position(|byte| *byte == 0)?;

    Some(String::from_utf8_lossy(&rest[..end]).into_owned())
}

fn is_exported(kind: u8) -> bool {
    kind & SYMBOL_STAB == 0
        && kind & SYMBOL_EXTERNAL != 0
        && kind & SYMBOL_TYPE == SYMBOL_IN_SECTION
}

pub fn exported_symbols(data: &[u8]) -> Vec<String> {
    let Ok(file) = parse(data) else {
        return Vec::new();
    };

    let Some(table) = file
        .loads
        .iter()
        .find(|raw| little(raw, 0) == Some(SYMBOL_TABLE))
    else {
        return Vec::new();
    };

    let field = |offset| little(table, offset).map(|value| value as usize);

    let (Some(symbols), Some(count), Some(strings), Some(strings_size)) =
        (field(8), field(12), field(16), field(20))
    else {
        return Vec::new();
    };

    let Some(strings) = data.get(strings..strings.saturating_add(strings_size)) else {
        return Vec::new();
    };

    let mut names: Vec<String> = (0..count)
        .filter_map(|index| {
            let entry = data.get(symbols + index * NLIST_64..symbols + (index + 1) * NLIST_64)?;
            is_exported(entry[4])
                .then(|| symbol_name(strings, little(entry, 0)? as usize))
                .flatten()
        })
        .collect();
    names.sort();
    names.dedup();

    names
}
