use std::io::Write;

use flate2::{Compression, Decompress, FlushDecompress, Status};

const GZIP_MAGIC: [u8; 2] = [0x1f, 0x8b];
const GZIP_HEADER: usize = 10;
const GZIP_FOOTER: usize = 8;
const FLAG_HEADER_CRC: u8 = 2;
const FLAG_EXTRA: u8 = 4;
const FLAG_NAME: u8 = 8;
const FLAG_COMMENT: u8 = 16;
const CHUNK: usize = 32 * 1024;
pub const DEFAULT_LIMIT: usize = 64 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wrapper {
    Raw,
    Zlib,
    Gzip,
}

impl Wrapper {
    pub fn named(name: &[u8]) -> Option<Self> {
        match name {
            b"deflate" => Some(Self::Raw),
            b"zlib" => Some(Self::Zlib),
            b"gzip" => Some(Self::Gzip),
            _ => None,
        }
    }
}

pub fn compress(data: &[u8], wrapper: Wrapper, level: u32) -> Result<Vec<u8>, String> {
    let level = Compression::new(level.min(9));
    let written = match wrapper {
        Wrapper::Raw => {
            let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), level);
            encoder.write_all(data).and_then(|()| encoder.finish())
        }
        Wrapper::Zlib => {
            let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), level);
            encoder.write_all(data).and_then(|()| encoder.finish())
        }
        Wrapper::Gzip => {
            let mut encoder = flate2::write::GzEncoder::new(Vec::new(), level);
            encoder.write_all(data).and_then(|()| encoder.finish())
        }
    };
    written.map_err(|_| "compression failed".to_owned())
}

pub struct Inflated {
    pub data: Vec<u8>,
    pub consumed: usize,
}

fn inflate(data: &[u8], zlib: bool, limit: usize) -> Result<Inflated, String> {
    let mut decoder = Decompress::new(zlib);
    let mut out = Vec::new();
    loop {
        let consumed = decoder.total_in() as usize;
        let room = limit.saturating_sub(out.len()).min(CHUNK);
        if room == 0 {
            return Err("decompressed data exceeds max_decompressed_size".to_owned());
        }
        out.reserve(room);
        let status = decoder
            .decompress_vec(&data[consumed..], &mut out, FlushDecompress::None)
            .map_err(|_| "failed to decompress string".to_owned())?;
        let progressed = decoder.total_in() as usize != consumed;
        match status {
            Status::StreamEnd => {
                return Ok(Inflated {
                    data: out,
                    consumed: decoder.total_in() as usize,
                });
            }
            _ if !progressed && out.len() < limit && decoder.total_in() as usize >= data.len() => {
                return Err("failed to decompress string".to_owned());
            }
            _ => {}
        }
    }
}

const ZLIB_DEFLATE_METHOD: u8 = 8;
const ZLIB_HEADER_DIVISOR: u16 = 31;

fn looks_zlib(data: &[u8]) -> bool {
    matches!(data, [first, second, ..] if first & 0x0f == ZLIB_DEFLATE_METHOD && (u16::from(*first) * 256 + u16::from(*second)) % ZLIB_HEADER_DIVISOR == 0)
}

pub struct Deflated {
    pub data: Vec<u8>,
    pub consumed: usize,
    pub checksum_present: bool,
    pub checksum_mismatch: bool,
}

pub fn decompress_any(data: &[u8], limit: usize) -> Result<Deflated, String> {
    if data.starts_with(&GZIP_MAGIC) {
        let (data, matched, consumed) = gunzip(data, limit)?;
        return Ok(Deflated {
            data,
            consumed,
            checksum_present: true,
            checksum_mismatch: !matched,
        });
    }
    let zlib = looks_zlib(data);
    let inflated = inflate(data, zlib, limit)?;
    Ok(Deflated {
        data: inflated.data,
        consumed: inflated.consumed,
        checksum_present: zlib,
        checksum_mismatch: false,
    })
}

fn skip_terminated(data: &[u8], at: usize) -> Option<usize> {
    data.get(at..)?
        .iter()
        .position(|&byte| byte == 0)
        .map(|end| at + end + 1)
}

fn gzip_body_start(data: &[u8]) -> Option<usize> {
    let flags = *data.get(3)?;
    let mut at = GZIP_HEADER;
    if flags & FLAG_EXTRA != 0 {
        let length = usize::from(u16::from_le_bytes([*data.get(at)?, *data.get(at + 1)?]));
        at += 2 + length;
    }
    if flags & FLAG_NAME != 0 {
        at = skip_terminated(data, at)?;
    }
    if flags & FLAG_COMMENT != 0 {
        at = skip_terminated(data, at)?;
    }
    if flags & FLAG_HEADER_CRC != 0 {
        at += 2;
    }
    (at <= data.len()).then_some(at)
}

pub fn gunzip(data: &[u8], limit: usize) -> Result<(Vec<u8>, bool, usize), String> {
    let invalid = || "invalid gzip data".to_owned();
    if !data.starts_with(&GZIP_MAGIC) || data.len() < GZIP_HEADER + GZIP_FOOTER {
        return Err(invalid());
    }
    let start = gzip_body_start(data).ok_or_else(invalid)?;
    let inflated = inflate(&data[start..], false, limit).map_err(|_| invalid())?;
    let footer_at = start + inflated.consumed;
    let footer = data
        .get(footer_at..footer_at + GZIP_FOOTER)
        .ok_or_else(invalid)?;
    let expected_crc = u32::from_le_bytes([footer[0], footer[1], footer[2], footer[3]]);
    let expected_size = u32::from_le_bytes([footer[4], footer[5], footer[6], footer[7]]);
    if inflated.data.len() as u32 != expected_size {
        return Err(invalid());
    }
    let mut crc = flate2::Crc::new();
    crc.update(&inflated.data);
    Ok((
        inflated.data,
        crc.sum() == expected_crc,
        footer_at + GZIP_FOOTER,
    ))
}
