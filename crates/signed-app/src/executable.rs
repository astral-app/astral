const MAGIC_64: u32 = 0xfeed_facf;
const FAT_MAGIC: u32 = 0xcafe_babe;
const CPU_ARM64: u32 = 0x0100_000c;
pub const HEADER_64: usize = 32;
const FAT_ENTRY: usize = 20;
const CODE_SIGNATURE: u32 = 0x1d;
const ENCRYPTION_INFO_64: u32 = 0x2c;
pub const DYLIB_LOADS: [u32; 4] = [0xc, 0x8000_0018, 0x8000_001f, 0x8000_0023];
const SUPER_BLOB: u32 = 0xfade_0cc0;
const ENTITLEMENTS_SLOT: u32 = 5;
const SIGNATURE_SLOT: u32 = 0x1_0000;
const BLOB_HEADER: usize = 8;

/// What an app's or extension's executable says about how it was signed.
#[derive(Debug, Default)]
pub struct Executable {
    pub entitlements: plist::Dictionary,
    pub has_certificate: bool,
    pub is_encrypted: bool,
    pub libraries: Vec<String>,
}

fn word(data: &[u8], offset: usize) -> Option<[u8; 4]> {
    data.get(offset..offset.checked_add(4)?)?.try_into().ok()
}

pub fn little(data: &[u8], offset: usize) -> Option<u32> {
    word(data, offset).map(u32::from_le_bytes)
}

fn big(data: &[u8], offset: usize) -> Option<u32> {
    word(data, offset).map(u32::from_be_bytes)
}

fn part(data: &[u8], offset: u32, length: u32) -> Option<&[u8]> {
    let start = offset as usize;
    data.get(start..start.checked_add(length as usize)?)
}

fn thin(data: &[u8]) -> Option<&[u8]> {
    if big(data, 0) != Some(FAT_MAGIC) {
        return Some(data);
    }

    (0..big(data, 4)? as usize).find_map(|index| {
        let entry = BLOB_HEADER + index * FAT_ENTRY;
        (big(data, entry)? == CPU_ARM64)
            .then(|| part(data, big(data, entry + 8)?, big(data, entry + 12)?))?
    })
}

pub fn library_name(load: &[u8]) -> Option<String> {
    let name = load.get(little(load, 8)? as usize..)?;
    let end = name.iter().position(|byte| *byte == 0)?;

    Some(String::from_utf8_lossy(&name[..end]).into_owned())
}

fn read_signature(signature: &[u8], found: &mut Executable) -> Option<()> {
    if big(signature, 0)? != SUPER_BLOB {
        return None;
    }

    for index in 0..big(signature, 8)? as usize {
        let entry = 12 + index * 8;
        let (slot, offset) = (big(signature, entry)?, big(signature, entry + 4)?);
        let length = big(signature, offset as usize + 4)?;
        let blob = part(signature, offset, length)?.get(BLOB_HEADER..)?;

        match slot {
            ENTITLEMENTS_SLOT => {
                if let Ok(plist::Value::Dictionary(values)) =
                    plist::Value::from_reader_xml(std::io::Cursor::new(blob))
                {
                    found.entitlements = values;
                }
            }
            SIGNATURE_SLOT => found.has_certificate = !blob.is_empty(),
            _ => {}
        }
    }

    Some(())
}

pub fn read(data: &[u8]) -> Option<Executable> {
    let data = thin(data)?;

    if little(data, 0)? != MAGIC_64 {
        return None;
    }

    let mut found = Executable::default();
    let mut offset = HEADER_64;

    for _ in 0..little(data, 16)? {
        let command = little(data, offset)?;
        let size = little(data, offset + 4)?;
        let load = part(data, offset as u32, size).filter(|load| load.len() >= BLOB_HEADER)?;

        match command {
            CODE_SIGNATURE => {
                if let Some(signature) = part(data, little(load, 8)?, little(load, 12)?) {
                    read_signature(signature, &mut found);
                }
            }
            ENCRYPTION_INFO_64 => found.is_encrypted = little(load, 16)? != 0,
            command if DYLIB_LOADS.contains(&command) => {
                found.libraries.extend(library_name(load));
            }
            _ => {}
        }

        offset += size as usize;
    }

    Some(found)
}
