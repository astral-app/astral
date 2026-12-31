use crate::axml::{append_string, put_u16, put_u32, read_pool, u16_at, u32_at};
use crate::axml_writer::string_pool;

const TABLE: u16 = 0x0002;
const PACKAGE: u16 = 0x0200;
const TYPE: u16 = 0x0201;
const TYPE_SPEC: u16 = 0x0202;
const TABLE_HEADER: usize = 12;
const PACKAGE_HEADER: usize = 288;
const PACKAGE_NAME_UNITS: usize = 128;
const TYPE_SPEC_HEADER: usize = 16;
const CONFIG_SIZE: usize = 64;
const TYPE_HEADER: usize = 20 + CONFIG_SIZE;
const DENSITY_OFFSET: usize = 14;
const ENTRY_SIZE: u16 = 8;
const STRING_VALUE: u8 = 0x03;
const SORTED_FLAG: u32 = 0x1;
pub const PACKAGE_ID: u8 = 0x7e;

pub struct Kind<'a> {
    pub name: &'a str,
    pub density: u16,
    pub files: Vec<(&'a str, String)>,
}

pub fn resource_id(kind: usize, entry: usize) -> u32 {
    (u32::from(PACKAGE_ID) << 24) | ((kind as u32 + 1) << 16) | entry as u32
}

fn chunk(kind: u16, header: &[u8], body: &[u8]) -> Vec<u8> {
    let mut chunk = Vec::with_capacity(8 + header.len() + body.len());
    chunk.extend_from_slice(&kind.to_le_bytes());
    chunk.extend_from_slice(&(8 + header.len() as u16).to_le_bytes());
    chunk.extend_from_slice(&(8 + header.len() as u32 + body.len() as u32).to_le_bytes());
    chunk.extend_from_slice(header);
    chunk.extend_from_slice(body);
    chunk
}

fn type_spec(id: u8, entries: usize) -> Vec<u8> {
    let mut header = vec![0; TYPE_SPEC_HEADER - 8];
    header[0] = id;
    put_u32(&mut header, 4, entries as u32);

    chunk(TYPE_SPEC, &header, &vec![0; entries * 4])
}

fn type_entries(id: u8, density: u16, keys: &[u32], values: &[u32]) -> Vec<u8> {
    let mut header = vec![0; TYPE_HEADER - 8];
    header[0] = id;
    put_u32(&mut header, 4, keys.len() as u32);
    put_u32(&mut header, 8, (TYPE_HEADER + keys.len() * 4) as u32);
    put_u32(&mut header, 12, CONFIG_SIZE as u32);
    put_u16(&mut header, 12 + DENSITY_OFFSET, density);
    let mut body = Vec::new();

    for index in 0..keys.len() {
        body.extend_from_slice(&(index as u32 * u32::from(ENTRY_SIZE) * 2).to_le_bytes());
    }

    for (key, value) in keys.iter().zip(values) {
        body.extend_from_slice(&ENTRY_SIZE.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(&key.to_le_bytes());
        body.extend_from_slice(&ENTRY_SIZE.to_le_bytes());
        body.extend_from_slice(&[0, STRING_VALUE]);
        body.extend_from_slice(&value.to_le_bytes());
    }

    chunk(TYPE, &header, &body)
}

fn package(name: &str, kinds: &[Kind], first_string: u32) -> Vec<u8> {
    let kind_names: Vec<String> = kinds.iter().map(|kind| kind.name.to_owned()).collect();
    let keys: Vec<String> = kinds
        .iter()
        .flat_map(|kind| kind.files.iter().map(|(key, _)| (*key).to_owned()))
        .collect();
    let type_strings = string_pool(&kind_names);
    let key_strings = string_pool(&keys);
    let mut header = vec![0; PACKAGE_HEADER - 8];
    put_u32(&mut header, 0, u32::from(PACKAGE_ID));

    for (index, unit) in name.encode_utf16().take(PACKAGE_NAME_UNITS - 1).enumerate() {
        put_u16(&mut header, 4 + index * 2, unit);
    }

    let pools = 4 + PACKAGE_NAME_UNITS * 2;
    put_u32(&mut header, pools, PACKAGE_HEADER as u32);
    put_u32(
        &mut header,
        pools + 8,
        (PACKAGE_HEADER + type_strings.len()) as u32,
    );
    let mut body = [type_strings, key_strings].concat();
    let mut next = 0u32;

    for (index, kind) in kinds.iter().enumerate() {
        let id = index as u8 + 1;
        let count = kind.files.len() as u32;
        let keys: Vec<u32> = (next..next + count).collect();
        let values: Vec<u32> = keys.iter().map(|key| first_string + key).collect();
        body.extend(type_spec(id, kind.files.len()));
        body.extend(type_entries(id, kind.density, &keys, &values));
        next += count;
    }

    chunk(PACKAGE, &header, &body)
}

fn packages(table: &[u8]) -> Result<Vec<u8>, String> {
    let mut found = Vec::new();
    let mut at = TABLE_HEADER;

    while at < table.len() {
        if u16_at(table, at)? == PACKAGE {
            found.push(u32_at(table, at + 8)? as u8);
        }

        at += (u32_at(table, at + 4)? as usize).max(8);
    }

    Ok(found)
}

pub fn add_package(table: &[u8], name: &str, kinds: &[Kind]) -> Result<Vec<u8>, String> {
    if u16_at(table, 0)? != TABLE {
        return Err("not a compiled resource table".into());
    }

    if packages(table)?.contains(&PACKAGE_ID) {
        return Err(format!(
            "the resource table already uses package {PACKAGE_ID:#x}"
        ));
    }

    let pool_size = u32_at(table, TABLE_HEADER + 4)? as usize;
    let mut pool = table
        .get(TABLE_HEADER..TABLE_HEADER + pool_size)
        .ok_or("the string pool runs past the resource table")?
        .to_vec();
    let first_string = read_pool(&pool)?.strings.len() as u32;
    let flags = u32_at(&pool, 16)? & !SORTED_FLAG;
    put_u32(&mut pool, 16, flags);

    for (_, file) in kinds.iter().flat_map(|kind| &kind.files) {
        pool = append_string(&pool, file)?;
    }

    let mut grown = table[..TABLE_HEADER].to_vec();
    grown.extend(pool);
    grown.extend_from_slice(&table[TABLE_HEADER + pool_size..]);
    grown.extend(package(name, kinds, first_string));
    let size = grown.len() as u32;
    put_u32(&mut grown, 4, size);
    put_u32(&mut grown, 8, u32_at(table, 8)? + 1);

    Ok(grown)
}

pub fn texts(table: &[u8]) -> Result<Vec<String>, String> {
    table
        .get(TABLE_HEADER..)
        .ok_or_else(|| "the resource table is cut off".to_owned())
        .and_then(read_pool)
        .map(|pool| pool.strings)
}

/// Gives the first text that `wanted` accepts new words, everywhere the table uses it.
pub fn rewrite_text(
    table: &[u8],
    wanted: impl Fn(&str) -> bool,
    rewritten: impl Fn(&str) -> Result<String, String>,
) -> Result<Option<Vec<u8>>, String> {
    if u16_at(table, 0)? != TABLE {
        return Err("not a compiled resource table".into());
    }

    let pool_size = u32_at(table, TABLE_HEADER + 4)? as usize;
    let pool = table
        .get(TABLE_HEADER..TABLE_HEADER + pool_size)
        .ok_or("the string pool runs past the resource table")?;
    let texts = read_pool(pool)?.strings;

    let Some(index) = texts.iter().position(|text| wanted(text)) else {
        return Ok(None);
    };

    let mut pool = append_string(pool, &rewritten(&texts[index])?)?;
    let offsets = usize::from(u16_at(&pool, 2)?);
    let added = u32_at(&pool, offsets + texts.len() * 4)?;
    put_u32(&mut pool, offsets + index * 4, added);
    let flags = u32_at(&pool, 16)? & !SORTED_FLAG;
    put_u32(&mut pool, 16, flags);

    let mut changed = table[..TABLE_HEADER].to_vec();
    changed.extend(pool);
    changed.extend_from_slice(&table[TABLE_HEADER + pool_size..]);
    let size = changed.len() as u32;
    put_u32(&mut changed, 4, size);

    Ok(Some(changed))
}
