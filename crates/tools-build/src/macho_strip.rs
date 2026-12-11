const MAGIC_64: u32 = 0xfeed_facf;
const FAT_MAGIC: u32 = 0xcafe_babe;
const HEADER_64: usize = 32;
const SEGMENT_64: u32 = 0x19;
const SYMTAB: u32 = 0x2;
const DYSYMTAB: u32 = 0xb;
const CODE_SIGNATURE: u32 = 0x1d;
const NLIST_64: usize = 16;
const INDIRECT_LOCAL: u32 = 0x8000_0000;
const INDIRECT_ABSOLUTE: u32 = 0x4000_0000;
const LINKEDIT: &[u8] = b"__LINKEDIT";
const LINKEDIT_DATA_COMMANDS: [u32; 9] = [
    0x1e,
    0x26,
    0x29,
    0x2b,
    0x2e,
    0x36,
    0x8000_0033,
    0x8000_0034,
    0x8000_0035,
];
const DYLD_INFO: [u32; 2] = [0x22, 0x8000_0022];

fn read(data: &[u8], offset: usize) -> Result<u32, String> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| format!("Mach-O is truncated at {offset}"))
}

fn read64(data: &[u8], offset: usize) -> Result<u64, String> {
    Ok(u64::from(read(data, offset)?) | u64::from(read(data, offset + 4)?) << 32)
}

fn write(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write64(data: &mut [u8], offset: usize, value: u64) {
    data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn align(value: usize, to: usize) -> usize {
    value.div_ceil(to) * to
}

#[derive(Default)]
struct Commands {
    symtab: Option<usize>,
    dysymtab: Option<usize>,
    linkedit: Option<usize>,
    signature: Option<usize>,
    data_end: usize,
}

fn segment_is_linkedit(data: &[u8], command: usize) -> bool {
    data.get(command + 8..command + 24)
        .is_some_and(|name| name.split(|byte| *byte == 0).next() == Some(LINKEDIT))
}

fn commands(data: &[u8]) -> Result<Commands, String> {
    if read(data, 0)? != MAGIC_64 {
        return Err("not a 64-bit little-endian Mach-O".into());
    }

    let count = read(data, 16)? as usize;
    let mut found = Commands::default();
    let mut at = HEADER_64;

    for _ in 0..count {
        let kind = read(data, at)?;
        let size = read(data, at + 4)? as usize;

        match kind {
            SYMTAB => found.symtab = Some(at),
            DYSYMTAB => found.dysymtab = Some(at),
            CODE_SIGNATURE => found.signature = Some(at),
            SEGMENT_64 if segment_is_linkedit(data, at) => found.linkedit = Some(at),
            kind if LINKEDIT_DATA_COMMANDS.contains(&kind) => {
                let end = read(data, at + 8)? as usize + read(data, at + 12)? as usize;
                found.data_end = found.data_end.max(end);
            }
            kind if DYLD_INFO.contains(&kind) => {
                for field in (8..48).step_by(8) {
                    let end =
                        read(data, at + field)? as usize + read(data, at + field + 4)? as usize;
                    found.data_end = found.data_end.max(end);
                }
            }
            _ => {}
        }

        at += size;
    }

    Ok(found)
}

struct Tables {
    symbols: Vec<u8>,
    indirect: Vec<u8>,
    strings: Vec<u8>,
    kept: u32,
    removed: u32,
}

fn symbol_name(data: &[u8], strings: usize, size: usize, index: u32) -> &[u8] {
    let start = strings + index as usize;
    let end = (strings + size).min(data.len());

    data.get(start..end)
        .and_then(|rest| rest.split(|byte| *byte == 0).next())
        .unwrap_or_default()
}

fn rebuild_tables(data: &[u8], symtab: usize, dysymtab: usize) -> Result<Tables, String> {
    let symbol_offset = read(data, symtab + 8)? as usize;
    let symbol_count = read(data, symtab + 12)? as usize;
    let string_offset = read(data, symtab + 16)? as usize;
    let string_size = read(data, symtab + 20)? as usize;
    let local_start = read(data, dysymtab + 8)? as usize;
    let local_count = read(data, dysymtab + 12)? as usize;
    let indirect_offset = read(data, dysymtab + 56)? as usize;
    let indirect_count = read(data, dysymtab + 60)? as usize;

    if local_start != 0 {
        return Err("local symbols do not come first".into());
    }

    let mut strings = vec![b' ', 0];
    let mut symbols = Vec::with_capacity((symbol_count - local_count) * NLIST_64);

    for index in local_count..symbol_count {
        let entry = symbol_offset + index * NLIST_64;
        let mut symbol = data
            .get(entry..entry + NLIST_64)
            .ok_or("symbol table runs past the file")?
            .to_vec();
        let name = symbol_name(data, string_offset, string_size, read(data, entry)?);

        if name.is_empty() {
            write(&mut symbol, 0, 0);
        } else {
            write(&mut symbol, 0, strings.len() as u32);
            strings.extend_from_slice(name);
            strings.push(0);
        }

        symbols.extend(symbol);
    }

    let mut indirect = Vec::with_capacity(indirect_count * 4);

    for index in 0..indirect_count {
        let value = read(data, indirect_offset + index * 4)?;
        let remapped = match value {
            value if value & (INDIRECT_LOCAL | INDIRECT_ABSOLUTE) != 0 => value,
            value if (value as usize) < local_count => INDIRECT_LOCAL,
            value => value - local_count as u32,
        };
        indirect.extend_from_slice(&remapped.to_le_bytes());
    }

    strings.resize(align(strings.len(), 8), 0);

    Ok(Tables {
        symbols,
        indirect,
        strings,
        kept: (symbol_count - local_count) as u32,
        removed: local_count as u32,
    })
}

fn shift_dysymtab(data: &mut [u8], dysymtab: usize, removed: u32) -> Result<(), String> {
    for field in [16, 24] {
        let index = read(data, dysymtab + field)?;
        write(data, dysymtab + field, index.saturating_sub(removed));
    }

    write(data, dysymtab + 12, 0);

    for field in [32, 40, 48, 64, 72] {
        if read(data, dysymtab + field + 4)? != 0 {
            return Err("Mach-O has a table of contents, module table or relocations".into());
        }
    }

    Ok(())
}

fn strip_thin(data: &[u8]) -> Result<Vec<u8>, String> {
    let found = commands(data)?;
    let (Some(symtab), Some(dysymtab), Some(linkedit)) =
        (found.symtab, found.dysymtab, found.linkedit)
    else {
        return Ok(data.to_vec());
    };

    let symbol_offset = read(data, symtab + 8)? as usize;

    if found.data_end > symbol_offset {
        return Err("linkedit data follows the symbol table".into());
    }

    let tables = rebuild_tables(data, symtab, dysymtab)?;
    let indirect_offset = symbol_offset + tables.symbols.len();
    let string_offset = align(indirect_offset + tables.indirect.len(), 8);
    let end = align(string_offset + tables.strings.len(), 16);
    let mut stripped = data[..symbol_offset].to_vec();
    stripped.extend(&tables.symbols);
    stripped.extend(&tables.indirect);
    stripped.resize(string_offset, 0);
    stripped.extend(&tables.strings);
    stripped.resize(end, 0);

    write(&mut stripped, symtab + 12, tables.kept);
    write(&mut stripped, symtab + 16, string_offset as u32);
    write(&mut stripped, symtab + 20, tables.strings.len() as u32);
    write(&mut stripped, dysymtab + 56, indirect_offset as u32);
    shift_dysymtab(&mut stripped, dysymtab, tables.removed)?;

    if let Some(signature) = found.signature {
        write(&mut stripped, signature + 8, end as u32);
        write(&mut stripped, signature + 12, 0);
    }

    let linkedit_offset = read64(data, linkedit + 40)?;
    write64(&mut stripped, linkedit + 48, end as u64 - linkedit_offset);

    Ok(stripped)
}

fn fat_entries(data: &[u8]) -> Option<Vec<[u32; 5]>> {
    let big = |offset: usize| {
        data.get(offset..offset + 4)
            .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };

    if big(0)? != FAT_MAGIC {
        return None;
    }

    (0..big(4)? as usize)
        .map(|index| {
            let entry = 8 + index * 20;
            Some([
                big(entry)?,
                big(entry + 4)?,
                big(entry + 8)?,
                big(entry + 12)?,
                big(entry + 16)?,
            ])
        })
        .collect()
}

fn strip_fat(data: &[u8], entries: &[[u32; 5]]) -> Result<Vec<u8>, String> {
    let slices: Vec<Vec<u8>> = entries
        .iter()
        .map(|[_, _, offset, size, _]| {
            data.get(*offset as usize..(*offset + *size) as usize)
                .ok_or_else(|| "fat slice runs past the file".to_owned())
                .and_then(strip_thin)
        })
        .collect::<Result<_, _>>()?;
    let mut output = FAT_MAGIC.to_be_bytes().to_vec();
    output.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    let mut offset = 8 + entries.len() * 20;
    let mut placed = Vec::new();

    for ([cpu, subtype, _, _, alignment], slice) in entries.iter().zip(&slices) {
        offset = align(offset, 1 << alignment);

        for value in [
            *cpu,
            *subtype,
            offset as u32,
            slice.len() as u32,
            *alignment,
        ] {
            output.extend_from_slice(&value.to_be_bytes());
        }

        placed.push(offset);
        offset += slice.len();
    }

    for (start, slice) in placed.into_iter().zip(slices) {
        output.resize(start, 0);
        output.extend(slice);
    }

    Ok(output)
}

pub fn strip_local_symbols(data: &[u8]) -> Result<Vec<u8>, String> {
    match fat_entries(data) {
        Some(entries) => strip_fat(data, &entries),
        None => strip_thin(data),
    }
}
