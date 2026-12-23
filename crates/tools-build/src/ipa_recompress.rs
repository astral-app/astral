use std::fs::File;
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use libdeflater::{CompressionLvl, Compressor};
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const WORKERS: usize = 4;
const SMALLEST: u64 = 4 << 10;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const VERSION: u16 = 20;
const MADE_BY_UNIX: u16 = 3 << 8 | VERSION;
const UTF8_NAMES: u16 = 1 << 11;
const DEFLATED: u16 = 8;
const REGULAR_FILE: u32 = 0o100_000;
const DEFAULT_MODE: u32 = 0o644;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Recompressed {
    pub before: u64,
    pub after: u64,
}

struct Entry {
    name: String,
    mode: u32,
    crc: u32,
    size: u32,
    packed: Vec<u8>,
}

fn failure(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn sizes(entry: &Entry) -> Result<Vec<u8>, String> {
    let packed = u32::try_from(entry.packed.len()).map_err(failure)?;
    let name = u16::try_from(entry.name.len()).map_err(failure)?;

    let mut fields = Vec::new();
    fields.extend(UTF8_NAMES.to_le_bytes());
    fields.extend(DEFLATED.to_le_bytes());
    fields.extend(0_u16.to_le_bytes());
    fields.extend((1_u16 << 5 | 1).to_le_bytes());
    fields.extend(entry.crc.to_le_bytes());
    fields.extend(packed.to_le_bytes());
    fields.extend(entry.size.to_le_bytes());
    fields.extend(name.to_le_bytes());

    Ok(fields)
}

fn single_entry_archive(entry: &Entry) -> Result<Vec<u8>, String> {
    let sizes = sizes(entry)?;
    let mut archive = Vec::with_capacity(entry.packed.len() + 2 * entry.name.len() + 128);
    archive.extend(LOCAL_HEADER.to_le_bytes());
    archive.extend(VERSION.to_le_bytes());
    archive.extend(&sizes);
    archive.extend(0_u16.to_le_bytes());
    archive.extend(entry.name.as_bytes());
    archive.extend(&entry.packed);

    let directory = u32::try_from(archive.len()).map_err(failure)?;
    archive.extend(CENTRAL_HEADER.to_le_bytes());
    archive.extend(MADE_BY_UNIX.to_le_bytes());
    archive.extend(VERSION.to_le_bytes());
    archive.extend(&sizes);
    archive.extend([0; 8]);
    archive.extend(((REGULAR_FILE | entry.mode & 0o7777) << 16).to_le_bytes());
    archive.extend(0_u32.to_le_bytes());
    archive.extend(entry.name.as_bytes());

    let directory_size = u32::try_from(archive.len()).map_err(failure)? - directory;
    archive.extend(END_OF_DIRECTORY.to_le_bytes());
    archive.extend([0; 4]);
    archive.extend(1_u16.to_le_bytes());
    archive.extend(1_u16.to_le_bytes());
    archive.extend(directory_size.to_le_bytes());
    archive.extend(directory.to_le_bytes());
    archive.extend(0_u16.to_le_bytes());

    Ok(archive)
}

fn packed_smaller(archive: &mut ZipArchive<File>, index: usize) -> Result<Option<Entry>, String> {
    let mut file = archive.by_index(index).map_err(failure)?;

    if file.compression() != CompressionMethod::Deflated || file.size() < SMALLEST {
        return Ok(None);
    }

    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(failure)?;
    let mut compressor = Compressor::new(CompressionLvl::best());
    let mut packed = vec![0; compressor.deflate_compress_bound(data.len())];
    let length = compressor
        .deflate_compress(&data, &mut packed)
        .map_err(failure)?;
    packed.truncate(length);

    if length as u64 >= file.compressed_size() {
        return Ok(None);
    }

    Ok(Some(Entry {
        name: file.name().map_err(failure)?.into_owned(),
        mode: file.unix_mode().unwrap_or(DEFAULT_MODE),
        crc: file.crc32(),
        size: u32::try_from(data.len()).map_err(failure)?,
        packed,
    }))
}

fn copy_packed(writer: &mut ZipWriter<File>, entry: &Entry) -> Result<(), String> {
    let mut single = ZipArchive::new(Cursor::new(single_entry_archive(entry)?)).map_err(failure)?;
    let file = single.by_index_raw(0).map_err(failure)?;

    writer.raw_copy_file(file).map_err(failure)
}

fn open(path: &Path) -> Result<ZipArchive<File>, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;

    ZipArchive::new(file).map_err(failure)
}

fn pack_next(
    path: &Path,
    next: &AtomicUsize,
    packed: &[OnceLock<Option<Entry>>],
) -> Result<(), String> {
    let mut archive = open(path)?;

    loop {
        let index = next.fetch_add(1, Ordering::Relaxed);

        let Some(slot) = packed.get(index) else {
            return Ok(());
        };

        let _ = slot.set(packed_smaller(&mut archive, index)?);
    }
}

fn pack(path: &Path, count: usize) -> Result<Vec<OnceLock<Option<Entry>>>, String> {
    let packed: Vec<OnceLock<Option<Entry>>> = (0..count).map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);

    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|_| scope.spawn(|| pack_next(path, &next, &packed)))
            .collect();

        workers.into_iter().try_for_each(|worker| {
            worker
                .join()
                .map_err(|_| "a compressor stopped".to_owned())?
        })
    })?;

    Ok(packed)
}

fn write(path: &Path, target: &Path) -> Result<(), String> {
    let mut archive = open(path)?;
    let packed = pack(path, archive.len())?;
    let mut writer = ZipWriter::new(File::create(target).map_err(failure)?);

    for (index, slot) in packed.into_iter().enumerate() {
        match slot.into_inner().flatten() {
            Some(entry) => copy_packed(&mut writer, &entry)?,
            None => {
                let file = archive.by_index_raw(index).map_err(failure)?;
                writer.raw_copy_file(file).map_err(failure)?;
            }
        }
    }

    writer.finish().map_err(failure)?;

    Ok(())
}

fn length(path: &Path) -> Result<u64, String> {
    std::fs::metadata(path)
        .map(|metadata| metadata.len())
        .map_err(failure)
}

pub fn recompress(path: &Path) -> Result<Recompressed, String> {
    let before = length(path)?;
    let temporary = path.with_file_name(format!(".astral-recompress-{}.ipa", std::process::id()));

    if let Err(error) = write(path, &temporary) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    std::fs::rename(&temporary, path).map_err(failure)?;

    Ok(Recompressed {
        before,
        after: length(path)?,
    })
}
