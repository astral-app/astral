use plist::{Dictionary, Value};
use sha2::{Digest, Sha256};

const MAGIC_64: u32 = 0xfeed_facf;
const FAT_MAGIC: u32 = 0xcafe_babe;
const HEADER_64: usize = 32;
const SEGMENT_64: u32 = 0x19;
const CODE_SIGNATURE: u32 = 0x1d;
const CODE_SIGNATURE_COMMAND: usize = 16;
const FILE_TYPE_EXECUTE: u32 = 2;
const PAGE_SHIFT: u8 = 12;
const PAGE_SIZE: usize = 1 << PAGE_SHIFT;
const SEGMENT_ALIGNMENT: u64 = 0x4000;
const SUPER_BLOB: u32 = 0xfade_0cc0;
const CODE_DIRECTORY: u32 = 0xfade_0c02;
const REQUIREMENTS: u32 = 0xfade_0c01;
const ENTITLEMENTS: u32 = 0xfade_7171;
const DER_ENTITLEMENTS: u32 = 0xfade_7172;
const BLOB_WRAPPER: u32 = 0xfade_0b01;
const SLOT_CODE_DIRECTORY: u32 = 0;
const SLOT_INFO: u32 = 1;
const SLOT_REQUIREMENTS: u32 = 2;
const SLOT_RESOURCES: u32 = 3;
const SLOT_ENTITLEMENTS: u32 = 5;
const SLOT_DER_ENTITLEMENTS: u32 = 7;
const SIGN_BIT: u8 = 0x80;
const NEGATIVE_PADDING: u8 = 0xff;
const SLOT_SIGNATURE: u32 = 0x1_0000;
const CODE_DIRECTORY_VERSION: u32 = 0x2_0400;
const CODE_DIRECTORY_HEADER: usize = 88;
const TEAM_OFFSET_FIELD: usize = 48;
const CMS_RESERVE: usize = 16 * 1024;
const CDHASH_SIZE: usize = 20;
const HASH_SIZE: usize = 32;
const HASH_SHA256: u8 = 2;
const FLAG_ADHOC: u32 = 0x2;
const EXEC_SEGMENT_MAIN_BINARY: u64 = 0x1;
const EXEC_SEGMENT_ALLOW_UNSIGNED: u64 = 0x10;
const GET_TASK_ALLOW: &str = "get-task-allow";
const TEXT_SEGMENT: &[u8] = b"__TEXT";
const LINKEDIT_SEGMENT: &[u8] = b"__LINKEDIT";

pub trait CmsSigner {
    fn team(&self) -> &str;
    fn sign(&self, code_directory: &[u8], cdhash: &[u8]) -> Result<Vec<u8>, String>;
}

#[derive(Clone, Copy, Default)]
pub struct Seal {
    pub info: [u8; HASH_SIZE],
    pub resources: [u8; HASH_SIZE],
}

#[derive(Default)]
pub struct SignOptions<'a> {
    pub identifier: &'a str,
    pub entitlements: Option<&'a Dictionary>,
    pub keep_existing: bool,
    pub seal: Option<Seal>,
    pub signer: Option<&'a dyn CmsSigner>,
}

pub fn cdhash(code_directory: &[u8]) -> [u8; CDHASH_SIZE] {
    let digest = Sha256::digest(code_directory);
    let mut truncated = [0u8; CDHASH_SIZE];
    truncated.copy_from_slice(&digest[..CDHASH_SIZE]);
    truncated
}

fn read_le(data: &[u8], offset: usize) -> Result<u32, String> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| format!("Mach-O truncated at {offset}"))
}

fn read_le64(data: &[u8], offset: usize) -> Result<u64, String> {
    data.get(offset..offset + 8)
        .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap_or_default()))
        .ok_or_else(|| format!("Mach-O truncated at {offset}"))
}

fn read_be(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn write_le(data: &mut [u8], offset: usize, value: u32) {
    data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn write_le64(data: &mut [u8], offset: usize, value: u64) {
    data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

fn align(value: usize, to: usize) -> usize {
    value.div_ceil(to) * to
}

struct Layout {
    command_count: u32,
    commands_size: usize,
    file_type: u32,
    first_section: usize,
    text: (u64, u64),
    linkedit: usize,
    signature: Option<usize>,
}

fn segment_name(data: &[u8], command: usize) -> &[u8] {
    let name = &data[command + 8..command + 24];
    let end = name
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(name.len());

    &name[..end]
}

fn layout(data: &[u8]) -> Result<Layout, String> {
    if read_le(data, 0)? != MAGIC_64 {
        return Err("only 64-bit little-endian Mach-O slices can be signed".into());
    }

    let command_count = read_le(data, 16)?;
    let commands_size = read_le(data, 20)? as usize;

    let mut layout = Layout {
        command_count,
        commands_size,
        file_type: read_le(data, 12)?,
        first_section: usize::MAX,
        text: (0, 0),
        linkedit: 0,
        signature: None,
    };

    let mut offset = HEADER_64;

    for _ in 0..command_count {
        let kind = read_le(data, offset)?;
        let size = read_le(data, offset + 4)? as usize;

        if size < 8 || offset + size > HEADER_64 + commands_size {
            return Err("invalid load command size".into());
        }

        if kind == SEGMENT_64 {
            let name = segment_name(data, offset);

            if name == TEXT_SEGMENT {
                layout.text = (read_le64(data, offset + 40)?, read_le64(data, offset + 48)?);
            }

            if name == LINKEDIT_SEGMENT {
                layout.linkedit = offset;
            }

            for index in 0..read_le(data, offset + 64)? as usize {
                let section_offset = read_le(data, offset + 72 + index * 80 + 48)? as usize;

                if section_offset != 0 {
                    layout.first_section = layout.first_section.min(section_offset);
                }
            }
        }

        if kind == CODE_SIGNATURE {
            layout.signature = Some(offset);
        }

        offset += size;
    }

    if layout.linkedit == 0 {
        return Err("Mach-O has no __LINKEDIT segment".into());
    }

    Ok(layout)
}

fn blob(magic: u32, payload: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(payload.len() + 8);
    bytes.extend_from_slice(&magic.to_be_bytes());
    bytes.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
    bytes.extend_from_slice(payload);

    bytes
}

fn der_length(length: usize) -> Vec<u8> {
    if length < 0x80 {
        return vec![length as u8];
    }

    let bytes: Vec<u8> = length
        .to_be_bytes()
        .into_iter()
        .skip_while(|byte| *byte == 0)
        .collect();

    std::iter::once(0x80 | bytes.len() as u8)
        .chain(bytes)
        .collect()
}

fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut bytes = vec![tag];
    bytes.extend(der_length(content.len()));
    bytes.extend_from_slice(content);

    bytes
}

fn der_integer(value: i64) -> Vec<u8> {
    let bytes = value.to_be_bytes();
    let mut start = 0;

    while start < 7
        && ((bytes[start] == 0 && bytes[start + 1] & SIGN_BIT == 0)
            || (bytes[start] == NEGATIVE_PADDING && bytes[start + 1] & SIGN_BIT != 0))
    {
        start += 1;
    }

    der(0x02, &bytes[start..])
}

fn der_dictionary(dictionary: &Dictionary) -> Result<Vec<u8>, String> {
    let mut entries: Vec<(&String, &Value)> = dictionary.iter().collect();
    entries.sort_by(|left, right| left.0.cmp(right.0));
    let mut content = Vec::new();

    for (key, value) in entries {
        let mut pair = der(0x0c, key.as_bytes());
        pair.extend(der_value(value)?);
        content.extend(der(0x30, &pair));
    }

    Ok(der(0xb0, &content))
}

fn der_value(value: &Value) -> Result<Vec<u8>, String> {
    match value {
        Value::Boolean(flag) => Ok(der(0x01, &[if *flag { 0xff } else { 0 }])),
        Value::String(text) => Ok(der(0x0c, text.as_bytes())),
        Value::Integer(number) => number
            .as_signed()
            .map(der_integer)
            .ok_or_else(|| "entitlement integer out of range".into()),
        Value::Array(items) => {
            let content: Result<Vec<Vec<u8>>, String> = items.iter().map(der_value).collect();
            Ok(der(0x30, &content?.concat()))
        }
        Value::Dictionary(dictionary) => der_dictionary(dictionary),
        _ => Err(
            "entitlements may hold only booleans, strings, integers, arrays and dictionaries"
                .into(),
        ),
    }
}

pub fn der_entitlements(entitlements: &Dictionary) -> Result<Vec<u8>, String> {
    let mut content = der_integer(1);
    content.extend(der_dictionary(entitlements)?);

    Ok(der(0x70, &content))
}

fn xml_entitlements(entitlements: &Dictionary) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    Value::Dictionary(entitlements.clone())
        .to_writer_xml(&mut bytes)
        .map_err(|error| format!("Failed to write entitlements: {error}"))?;

    Ok(bytes)
}

fn existing_identifier(data: &[u8]) -> Option<String> {
    let signature = crate::macho::code_signature_blob(data)?;
    let count = read_be(signature, 8)? as usize;

    (0..count).find_map(|index| {
        let entry = 12 + index * 8;

        if read_be(signature, entry)? != SLOT_CODE_DIRECTORY {
            return None;
        }

        let directory = signature.get(read_be(signature, entry + 4)? as usize..)?;
        let name = directory.get(read_be(directory, 20)? as usize..)?;
        let end = name.iter().position(|byte| *byte == 0)?;
        Some(String::from_utf8_lossy(&name[..end]).into_owned())
    })
}

fn final_entitlements(data: &[u8], options: &SignOptions) -> Option<Dictionary> {
    let mut merged = if options.keep_existing {
        crate::macho::entitlement_dictionary(data).unwrap_or_default()
    } else {
        Dictionary::new()
    };

    for (key, value) in options.entitlements.into_iter().flatten() {
        merged.insert(key.clone(), value.clone());
    }

    (!merged.is_empty()).then_some(merged)
}

struct Blobs {
    special: Vec<(u32, Vec<u8>)>,
    sealed: Vec<(u32, [u8; HASH_SIZE])>,
    exec_flags: u64,
}

impl Blobs {
    fn special_slots(&self) -> usize {
        self.special
            .iter()
            .map(|(slot, _)| *slot)
            .chain(self.sealed.iter().map(|(slot, _)| *slot))
            .max()
            .unwrap_or(0) as usize
    }

    fn slot_hash(&self, slot: usize) -> [u8; HASH_SIZE] {
        let blob = self
            .special
            .iter()
            .find(|(kind, _)| *kind as usize == slot)
            .map(|(_, bytes)| Sha256::digest(bytes).into());
        let sealed = || {
            self.sealed
                .iter()
                .find(|(kind, _)| *kind as usize == slot)
                .map(|(_, hash)| *hash)
        };

        blob.or_else(sealed).unwrap_or([0u8; HASH_SIZE])
    }
}

fn sealed_hashes(seal: Option<Seal>) -> Vec<(u32, [u8; HASH_SIZE])> {
    seal.map(|seal| vec![(SLOT_INFO, seal.info), (SLOT_RESOURCES, seal.resources)])
        .unwrap_or_default()
}

fn special_blobs(
    entitlements: Option<&Dictionary>,
    file_type: u32,
    seal: Option<Seal>,
) -> Result<Blobs, String> {
    let mut special = vec![(SLOT_REQUIREMENTS, blob(REQUIREMENTS, &0u32.to_be_bytes()))];

    let mut exec_flags = if file_type == FILE_TYPE_EXECUTE {
        EXEC_SEGMENT_MAIN_BINARY
    } else {
        0
    };

    if let Some(values) = entitlements {
        special.push((
            SLOT_ENTITLEMENTS,
            blob(ENTITLEMENTS, &xml_entitlements(values)?),
        ));
        special.push((
            SLOT_DER_ENTITLEMENTS,
            blob(DER_ENTITLEMENTS, &der_entitlements(values)?),
        ));

        if values.get(GET_TASK_ALLOW).and_then(Value::as_boolean) == Some(true) {
            exec_flags |= EXEC_SEGMENT_ALLOW_UNSIGNED;
        }
    }

    Ok(Blobs {
        special,
        sealed: sealed_hashes(seal),
        exec_flags,
    })
}

fn strings_size(directory: &Directory) -> usize {
    directory.identifier.len() + 1 + directory.team.map_or(0, |team| team.len() + 1)
}

fn code_directory_size(directory: &Directory, special_slots: usize, code_slots: usize) -> usize {
    CODE_DIRECTORY_HEADER + strings_size(directory) + (special_slots + code_slots) * HASH_SIZE
}

fn signature_size(directory: &Directory, blobs: &Blobs, code_slots: usize) -> usize {
    let index = 12 + (blobs.special.len() + 2) * 8;
    let special: usize = blobs.special.iter().map(|(_, bytes)| bytes.len()).sum();
    let cms = if directory.team.is_some() {
        CMS_RESERVE
    } else {
        0
    };

    index + code_directory_size(directory, blobs.special_slots(), code_slots) + special + 8 + cms
}

struct Directory<'a> {
    identifier: &'a str,
    team: Option<&'a str>,
    code_limit: usize,
    text: (u64, u64),
    exec_flags: u64,
}

fn code_directory(data: &[u8], directory: &Directory, blobs: &Blobs) -> Vec<u8> {
    let special_slots = blobs.special_slots();
    let code_slots = directory.code_limit.div_ceil(PAGE_SIZE);
    let identifier_offset = CODE_DIRECTORY_HEADER;
    let team_offset = identifier_offset + directory.identifier.len() + 1;
    let hash_offset = identifier_offset + strings_size(directory) + special_slots * HASH_SIZE;
    let length = code_directory_size(directory, special_slots, code_slots);
    let flags = if directory.team.is_some() {
        0
    } else {
        FLAG_ADHOC
    };
    let mut bytes = Vec::with_capacity(length);

    for value in [
        CODE_DIRECTORY,
        length as u32,
        CODE_DIRECTORY_VERSION,
        flags,
        hash_offset as u32,
        identifier_offset as u32,
        special_slots as u32,
        code_slots as u32,
        directory.code_limit as u32,
    ] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }

    bytes.extend_from_slice(&[HASH_SIZE as u8, HASH_SHA256, 0, PAGE_SHIFT]);
    bytes.extend_from_slice(&[0u8; 16]);
    bytes.extend_from_slice(&0u64.to_be_bytes());
    bytes.extend_from_slice(&directory.text.0.to_be_bytes());
    bytes.extend_from_slice(&directory.text.1.to_be_bytes());
    bytes.extend_from_slice(&directory.exec_flags.to_be_bytes());
    bytes.extend_from_slice(directory.identifier.as_bytes());
    bytes.push(0);

    if let Some(team) = directory.team {
        bytes[TEAM_OFFSET_FIELD..TEAM_OFFSET_FIELD + 4]
            .copy_from_slice(&(team_offset as u32).to_be_bytes());
        bytes.extend_from_slice(team.as_bytes());
        bytes.push(0);
    }

    for slot in (1..=special_slots).rev() {
        bytes.extend_from_slice(&blobs.slot_hash(slot));
    }

    for page in data[..directory.code_limit].chunks(PAGE_SIZE) {
        bytes.extend_from_slice(&Sha256::digest(page));
    }

    bytes
}

fn super_blob(directory: Vec<u8>, blobs: &Blobs, cms: &[u8]) -> Vec<u8> {
    let mut entries: Vec<(u32, Vec<u8>)> = vec![(SLOT_CODE_DIRECTORY, directory)];
    entries.extend(blobs.special.iter().cloned());
    entries.push((SLOT_SIGNATURE, blob(BLOB_WRAPPER, cms)));
    let index_size = 12 + entries.len() * 8;
    let total = index_size + entries.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
    let mut bytes = Vec::with_capacity(total);

    for value in [SUPER_BLOB, total as u32, entries.len() as u32] {
        bytes.extend_from_slice(&value.to_be_bytes());
    }

    let mut offset = index_size;

    for (slot, entry) in &entries {
        bytes.extend_from_slice(&slot.to_be_bytes());
        bytes.extend_from_slice(&(offset as u32).to_be_bytes());
        offset += entry.len();
    }

    for (_, entry) in entries {
        bytes.extend(entry);
    }

    bytes
}

fn add_signature_command(data: &mut [u8], layout: &Layout) -> Result<usize, String> {
    let at = HEADER_64 + layout.commands_size;

    if at + CODE_SIGNATURE_COMMAND > layout.first_section
        || data[at..at + CODE_SIGNATURE_COMMAND]
            .iter()
            .any(|byte| *byte != 0)
    {
        return Err("Mach-O has no room for a code signature load command".into());
    }

    write_le(data, at, CODE_SIGNATURE);
    write_le(data, at + 4, CODE_SIGNATURE_COMMAND as u32);
    write_le(data, 16, layout.command_count + 1);
    write_le(
        data,
        20,
        (layout.commands_size + CODE_SIGNATURE_COMMAND) as u32,
    );

    Ok(at)
}

fn sign_thin(data: &[u8], options: &SignOptions) -> Result<Vec<u8>, String> {
    let layout = layout(data)?;
    let identifier = match options.seal {
        Some(_) => options.identifier.to_owned(),
        None => existing_identifier(data).unwrap_or_else(|| options.identifier.to_owned()),
    };
    let entitlements = final_entitlements(data, options);
    let blobs = special_blobs(entitlements.as_ref(), layout.file_type, options.seal)?;
    let linkedit_offset = read_le64(data, layout.linkedit + 40)? as usize;
    let mut signed = data.to_vec();

    let (command, code_limit) = match layout.signature {
        Some(command) => (command, read_le(data, command + 8)? as usize),
        None => {
            let end = linkedit_offset + read_le64(data, layout.linkedit + 48)? as usize;
            (add_signature_command(&mut signed, &layout)?, align(end, 16))
        }
    };

    signed.resize(code_limit, 0);
    let directory = Directory {
        identifier: &identifier,
        team: options.signer.map(CmsSigner::team),
        code_limit,
        text: layout.text,
        exec_flags: blobs.exec_flags,
    };
    let size = align(
        signature_size(&directory, &blobs, code_limit.div_ceil(PAGE_SIZE)),
        16,
    );
    write_le(&mut signed, command + 8, code_limit as u32);
    write_le(&mut signed, command + 12, size as u32);
    let linkedit_size = (code_limit + size - linkedit_offset) as u64;
    write_le64(&mut signed, layout.linkedit + 48, linkedit_size);
    let virtual_size = read_le64(data, layout.linkedit + 32)?
        .max(linkedit_size.div_ceil(SEGMENT_ALIGNMENT) * SEGMENT_ALIGNMENT);
    write_le64(&mut signed, layout.linkedit + 32, virtual_size);

    let code_directory = code_directory(&signed, &directory, &blobs);
    let cms = match options.signer {
        Some(signer) => signer.sign(&code_directory, &cdhash(&code_directory))?,
        None => Vec::new(),
    };

    let mut signature = super_blob(code_directory, &blobs, &cms);

    if signature.len() > size {
        return Err(format!(
            "code signature needs {} bytes but {size} were reserved",
            signature.len()
        ));
    }

    signature.resize(size, 0);
    signed.extend(signature);

    Ok(signed)
}

fn fat_entries(data: &[u8]) -> Option<Vec<[u32; 5]>> {
    if read_be(data, 0)? != FAT_MAGIC {
        return None;
    }

    let count = read_be(data, 4)? as usize;

    (0..count)
        .map(|index| {
            let entry = 8 + index * 20;
            Some([
                read_be(data, entry)?,
                read_be(data, entry + 4)?,
                read_be(data, entry + 8)?,
                read_be(data, entry + 12)?,
                read_be(data, entry + 16)?,
            ])
        })
        .collect()
}

fn sign_fat(data: &[u8], entries: &[[u32; 5]], options: &SignOptions) -> Result<Vec<u8>, String> {
    let slices: Result<Vec<Vec<u8>>, String> = entries
        .iter()
        .map(|[_, _, offset, size, _]| {
            let slice = data
                .get(*offset as usize..(*offset + *size) as usize)
                .ok_or("fat slice runs past the file")?;
            sign_thin(slice, options)
        })
        .collect();
    let slices = slices?;
    let mut output = Vec::new();
    output.extend_from_slice(&FAT_MAGIC.to_be_bytes());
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

pub fn sign(data: &[u8], options: &SignOptions) -> Result<Vec<u8>, String> {
    match fat_entries(data) {
        Some(entries) => sign_fat(data, &entries, options),
        None => sign_thin(data, options),
    }
}
